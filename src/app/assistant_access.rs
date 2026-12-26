//! What the main window lets the tools of the AI assistant reach.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use relm4::ComponentSender;
use relm4::gtk::glib;
use relm4::gtk::prelude::GtkWindowExt;
use relm4::tokio::sync::oneshot;
use serde_json::{Value, json};

use super::{AppInput, AppModel, RunScope, all_query_indices, execution_context_review_reason};
use crate::assistant::tools::{AppAccess, JobFacts, Link, Pending, Screen, TemplateFacts, hide_folders, run_outcome};
use crate::assistant::window_tools::{Errand, WindowTools};
use crate::prompt_validation::validate_report_prompts;
use crate::application_database::ApplicationDatabase;
use crate::assistant::tools::{JobRecord, JobValue};
use crate::state::ConnectionProfile;
use crate::state::template::AktFileV1;
use crate::ui::workspace::page_layout::template_preview::make_thumbnail;
use crate::state::{AppState, OpenReportState, ReportDefinition};
use crate::ui::ShellCommand;

/// Work of the assistant on its way to the window.
pub(crate) struct AssistantErrand(Errand);

impl std::fmt::Debug for AssistantErrand {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("AssistantErrand")
    }
}

impl AssistantErrand {
    pub(super) fn run(self, model: &mut AppModel, sender: &ComponentSender<AppModel>) {
        (self.0)(&mut MainWindow { model, sender });
    }
}

/// The tools of the assistant, posting their work to the window that receives `input`.
pub(super) fn toolbox(input: relm4::Sender<AppInput>) -> WindowTools {
    WindowTools::new(Box::new(move |errand| {
        input.emit(AppInput::Assistant(AssistantErrand(errand)));
    }))
}

/// How often a run the assistant waits for is looked at.
const RUN_CHECK: Duration = Duration::from_millis(300);

/// Waits for a run to end. Looking stops when it has.
fn watch_run(report_id: u64, input: relm4::Sender<AppInput>) -> Pending<Result<Value, String>> {
    let (reply, answer) = oneshot::channel();
    let reply = Arc::new(Mutex::new(Some(reply)));
    // Followed until the run has ended, even when nothing waits for it any more, so that the app knows it is no longer
    // one the assistant started.
    let ended = Arc::new(AtomicBool::new(false));
    glib::timeout_add_local(RUN_CHECK, move || {
        if ended.load(Ordering::Relaxed) {
            return glib::ControlFlow::Break;
        }
        let (reply, ended) = (reply.clone(), ended.clone());
        input.emit(AppInput::Assistant(AssistantErrand(Box::new(move |app| {
            let Some(outcome) = run_outcome(app.state(), report_id) else { return };
            // Two looks can be on their way at once; what the second finds may be about a later run.
            if ended.swap(true, Ordering::Relaxed) {
                return;
            }
            app.assistant_run_ended(report_id);
            if let Some(reply) = reply.lock().unwrap_or_else(PoisonError::into_inner).take() {
                let _ = reply.send(outcome);
            }
        }))));
        glib::ControlFlow::Continue
    });
    Box::pin(async { answer.await.unwrap_or_else(|_| Err(String::from("The run could not be followed."))) })
}

type DatabaseWork<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, String>> + 'a>>;

/// Does some work in the application database and waits for it, as the windows of the app do for their own small reads
/// and writes.
fn with_database<T>(work: impl for<'a> FnOnce(&'a mut ApplicationDatabase) -> DatabaseWork<'a, T>) -> Result<T, String> {
    let service = crate::assistant::service::current().ok_or("The scheduled jobs cannot be reached.")?;
    let database = service.database();
    service.runtime().block_on(async {
        let mut database = database.lock().await;
        work(&mut database).await
    })
}

struct MainWindow<'a> {
    model: &'a mut AppModel,
    sender: &'a ComponentSender<AppModel>,
}

impl AppAccess for MainWindow<'_> {
    fn state(&self) -> &AppState {
        &self.model.state
    }

    fn page_view(&self, report_id: u64) -> (&'static str, Option<String>) {
        crate::ui::workspace::page_layout::screen_of(report_id)
    }

    fn edit_report(&mut self, report_id: u64, edit: &mut dyn FnMut(&mut OpenReportState)) -> Result<(), String> {
        let report = self
            .model
            .state
            .loaded_reports
            .iter_mut()
            .find(|report| report.id == report_id)
            .ok_or_else(|| String::from("The report is no longer open."))?;
        let before = report.report.page_layout.clone();
        edit(report);
        report.outside_revision += 1;
        // The open page editor can take the change back with Undo, like one of its own.
        if crate::ui::workspace::page_layout::record_outside_edit(report_id, before.as_ref(), report.report.page_layout.as_ref()) {
            report.can_undo = true;
            report.can_redo = false;
        }
        self.model.sync_shell_state();
        self.model.sync_accelerators();
        Ok(())
    }

    fn add_report(&mut self, mut definition: ReportDefinition) -> Result<u64, String> {
        let report_id = self.model.next_report_id;
        self.model.next_report_id += 1;
        let connection = definition.connection_name.clone();
        let schema = self.model.resolve_report_schema(connection.as_deref(), None);
        definition.selected_schema.clone_from(&schema);
        let validation = validate_report_prompts(&definition).prompts;
        self.model.state.loaded_reports.push(OpenReportState::new(report_id, definition, connection, schema, None, true, validation));
        self.model.state.show_report(report_id);
        self.model.state.selected_report_elements.clear();
        self.model.sync_report_connection_usage();
        self.model.sync_shell_state();
        self.model.sync_accelerators();
        Ok(report_id)
    }

    fn discard_report(&mut self, report_id: u64) -> Result<(), String> {
        self.model.close_report(report_id);
        Ok(())
    }

    fn save_report(&mut self, report_id: u64) -> Result<(), String> {
        let path = self
            .model
            .state
            .loaded_reports
            .iter()
            .find(|report| report.id == report_id)
            .and_then(|report| report.file_path.clone())
            .ok_or_else(|| String::from("The report has no file."))?;
        self.model.persist_report_to_path(report_id, path).map_err(|_| String::from("The report could not be saved."))
    }

    fn run_report(&mut self, report_id: u64) -> Pending<Result<Value, String>> {
        let refused = |reason: &str| -> Pending<Result<Value, String>> {
            let reason = reason.to_owned();
            Box::pin(async { Err(reason) })
        };
        let Some(report) = self.model.state.loaded_reports.iter().find(|report| report.id == report_id) else {
            return refused("The report is no longer open.");
        };
        // The same check the app makes before it would ask the user to review an unsafe run: that is never asked for
        // on the assistant's behalf.
        if execution_context_review_reason(report, &self.model.state.connection_profiles, &all_query_indices(report)).is_some() {
            return refused("This tool call was automatically rejected: the report is not known to only read. No query was run.");
        }
        // The assistant acts for the user, so this is the same as a refresh: every query runs.
        self.model.start_report_execution(report_id, RunScope::All, self.sender);
        let ours = self.model.state.loaded_reports.iter().any(|report| report.id == report_id && report.active_execution_token.is_some());
        if ours {
            self.model.assistant_runs.insert(report_id);
        }
        watch_run(report_id, self.sender.input_sender().clone())
    }

    fn cancel_assistant_runs(&mut self) {
        for report_id in std::mem::take(&mut self.model.assistant_runs) {
            self.model.cancel_report_execution(report_id);
        }
    }

    fn assistant_run_ended(&mut self, report_id: u64) {
        self.model.assistant_runs.remove(&report_id);
    }

    fn export_report(&mut self, report_id: u64) -> Result<(), String> {
        if !self.model.state.loaded_reports.iter().any(|report| report.id == report_id) {
            return Err(String::from("The report is no longer open."));
        }
        if self.model.state.active_report_id != Some(report_id) {
            self.model.state.show_report(report_id);
            self.model.sync_shell_state();
            self.model.sync_accelerators();
        }
        self.model.handle_command(ShellCommand::Export, self.sender);
        Ok(())
    }

    fn chat_image(&self, id: &str) -> Result<(crate::assistant::chat_images::ChatImage, Vec<u8>), String> {
        let images = crate::assistant::chat_images::ChatImages::new(crate::assistant::chat_images::ChatImages::default_directory()?);
        Ok((images.info(id)?, images.png(id)?))
    }

    fn set_setting(&mut self, key: &str, value: &Value) -> Result<(), String> {
        let (_, change) = crate::app_settings::with_preference_json(&self.model.state.settings, key, value)?;
        self.model.change_preference(key, change)
    }

    fn set_connections(&mut self, connections: Vec<ConnectionProfile>) -> Result<(), String> {
        if crate::ui::connection_windows_open() {
            return Err(String::from("A window that edits connections is open. Close it and try again."));
        }
        self.model.replace_connections(connections, self.sender)
    }

    fn odbc_drivers(&self) -> Vec<String> {
        crate::ui::installed_odbc_drivers()
    }

    fn jobs_using_connection(&self, connection: &str) -> Result<Vec<String>, String> {
        let service = crate::assistant::service::current().ok_or("The scheduled jobs cannot be read.")?;
        let database = service.database();
        service.runtime().block_on(async {
            let database = database.lock().await;
            let mut using = Vec::new();
            for job in database.jobs().await? {
                let report = crate::report_storage::import_report(&database.snapshot_path(&job.snapshot_id)?);
                // A job whose report cannot be read is named, as it may well use it.
                let uses = report.map_or(true, |report| report.queries_for_storage().iter().any(|query| query.connection_name.as_deref() == Some(connection)));
                if uses {
                    using.push(job.name);
                }
            }
            Ok(using)
        })
    }

    fn templates(&self) -> Vec<TemplateFacts> {
        let Ok(catalog) = crate::template_catalog::current() else { return Vec::new() };
        let open = crate::ui::template_editor_window::open_template_ids();
        catalog
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|entry| {
                let summary = entry.summary.ok()?;
                Some(TemplateFacts {
                    open_in_editor: open.contains(&entry.id),
                    id: entry.id,
                    title: summary.title,
                    description: summary.description,
                    page_size: summary.page_size,
                })
            })
            .collect()
    }

    fn template_file(&self, id: &str) -> Result<Option<AktFileV1>, String> {
        if !self.templates().iter().any(|template| template.id == id) {
            return Ok(None);
        }
        Ok(Some(crate::template_catalog::current()?.open(id)?.file))
    }

    fn write_template(&mut self, id: &str, file: Option<AktFileV1>) -> Result<String, String> {
        let catalog = crate::template_catalog::current()?;
        // The catalog also knows deleted templates, which saving brings back.
        let record = if id.is_empty() { None } else { catalog.record(id)? };
        if !id.is_empty() && record.is_none() {
            return Err(String::from("The template no longer exists."));
        }
        let id = match file {
            Some(mut file) => {
                file.thumbnail = Some(make_thumbnail(&file)?);
                let existing = record.as_ref().map(|record| (record.id.as_str(), record.revision));
                catalog.save(existing, &file, false).map_err(|error| error.to_string())?.id
            }
            None => {
                catalog.delete(id)?;
                id.to_owned()
            }
        };
        crate::ui::templates_window::refresh();
        Ok(id)
    }

    fn template(&self, id: &str) -> Result<Value, String> {
        // The list comes first, so that an id can never name a file of its own choosing.
        if !self.templates().iter().any(|template| template.id == id) {
            return Err(format!("There is no template with id {id}. It may have been deleted. Use list_templates."));
        }
        let file = crate::template_catalog::current()?.open(id)?.file;
        let mut layout = serde_json::to_value(&file.page_layout).map_err(|_| String::from("The template could not be read."))?;
        if let Some(pages) = layout.get_mut("page_definitions").and_then(Value::as_array_mut) {
            for page in pages.iter_mut().filter_map(Value::as_object_mut) {
                page.remove("thumbnail");
            }
        }
        hide_folders(&mut layout);
        Ok(json!({ "template_id": id, "template": file.template, "page_layout": layout }))
    }

    fn jobs(&self) -> Pending<Result<Vec<JobFacts>, String>> {
        let Some(service) = crate::assistant::service::current() else {
            return Box::pin(async { Err(String::from("The scheduled jobs cannot be read.")) });
        };
        let database = service.database();
        let read = service.runtime().spawn(async move {
            let jobs = database.lock().await.jobs().await?;
            Ok::<_, String>(
                jobs.into_iter()
                    .map(|job| JobFacts {
                        id: job.id,
                        name: job.name,
                        report_title: job.report_title,
                        enabled: job.enabled,
                        last_run_utc: job
                            .last_run_at
                            .and_then(|at| chrono::DateTime::from_timestamp(at, 0))
                            .map(|at| at.format("%Y-%m-%d %H:%M").to_string()),
                        last_status: job.last_status,
                    })
                    .collect(),
            )
        });
        Box::pin(async { read.await.map_err(|_| String::from("The scheduled jobs could not be read."))? })
    }

    fn job(&self, id: &str) -> Result<Option<JobRecord>, String> {
        with_database(|database| {
            let id = id.to_owned();
            Box::pin(async move {
                let Some(job) = database.jobs().await?.into_iter().find(|job| job.id == id) else { return Ok(None) };
                Ok(Some(JobRecord {
                    value: JobValue {
                        name: job.name,
                        enabled: job.enabled,
                        configuration: serde_json::from_str(&job.configuration_json).map_err(|_| String::from("The job cannot be read."))?,
                        snapshot_id: job.snapshot_id,
                        source_path: job.source_path,
                        source_filename: job.source_filename,
                        report_title: job.report_title,
                        file_hash: job.file_hash,
                        imported_at: job.imported_at,
                    },
                    last_status: job.last_status,
                    last_result: job.last_result,
                }))
            })
        })
    }

    fn job_report(&self, snapshot_id: &str) -> Result<ReportDefinition, String> {
        let snapshot_id = snapshot_id.to_owned();
        let path = with_database(|database| Box::pin(async move { database.snapshot_path(&snapshot_id) }))?;
        crate::report_storage::import_report(&path)
    }

    fn write_job(&mut self, id: &str, value: Option<JobValue>) -> Result<String, String> {
        let id = id.to_owned();
        with_database(|database| {
            Box::pin(async move {
                let now = crate::scheduler::manager::now();
                let existing = database.jobs().await?.into_iter().find(|job| job.id == id);
                match value {
                    None => {
                        database.delete_job(&id, now).await?;
                        Ok(id)
                    }
                    Some(value) if id.is_empty() => {
                        let source = value.source_path.ok_or("The job has no report.")?;
                        Ok(database.create_job(&value.name, std::path::Path::new(&source), &value.configuration, value.enabled, now).await?.id)
                    }
                    Some(value) => {
                        if let Some(job) = existing {
                            if job.snapshot_id != value.snapshot_id {
                                return Err(String::from("The report of the job has been replaced since."));
                            }
                            database.update_job_options(&id, &value.name, &value.configuration, now).await?;
                            database.set_job_enabled(&id, value.enabled, now).await?;
                        } else {
                            let job = crate::application_database::jobs::Model {
                                id: id.clone(),
                                name: value.name,
                                snapshot_id: value.snapshot_id,
                                source_path: value.source_path,
                                imported_at: value.imported_at,
                                report_title: value.report_title,
                                source_filename: value.source_filename,
                                file_hash: value.file_hash,
                                revision: 1,
                                enabled: value.enabled,
                                last_enabled_at: None,
                                last_run_at: None,
                                checkpoint_at: None,
                                configuration_json: value.configuration.to_string(),
                                last_status: None,
                                last_result: None,
                                last_outputs_json: None,
                                run_count: 0,
                            };
                            database.restore_job(job, now).await?;
                        }
                        Ok(id)
                    }
                }
            })
        })
    }

    fn run_job(&mut self, id: &str) -> Result<(), String> {
        let id = id.to_owned();
        with_database(|database| Box::pin(async move { database.run_now(&id, crate::scheduler::manager::now()).await }))
    }

    fn follow(&mut self, link: Link) {
        match link {
            Link::Setting(key) => {
                let Some(setting) = crate::assistant::tools::setting_keys::find(&key) else { return };
                self.preferences(setting.section, setting.title);
            }
            Link::Tool(name) => self.preferences("AI Assistant", &name),
            Link::Screen(screen) => {
                let command = match screen {
                    Screen::Preferences => ShellCommand::Preferences,
                    Screen::Connections => ShellCommand::ManageConnections,
                    Screen::Templates => ShellCommand::ManageTemplates,
                    Screen::Scheduler => ShellCommand::ManageSchedules,
                };
                self.model.handle_command(command, self.sender);
            }
            Link::Report { report_id, page_set } => {
                if !self.model.state.loaded_reports.iter().any(|report| report.id == report_id) {
                    return;
                }
                if let Some(page_set) = page_set {
                    crate::ui::workspace::page_layout::show_page_set(report_id, &page_set);
                }
                if self.model.state.active_report_id != Some(report_id) {
                    self.model.state.show_report(report_id);
                    self.model.sync_shell_state();
                    self.model.sync_accelerators();
                }
                self.model.shell_root_window().present();
            }
        }
    }
}

impl MainWindow<'_> {
    fn preferences(&mut self, section: &str, row: &str) {
        crate::ui::request_preferences_section(section);
        crate::ui::request_preferences_highlight(row);
        self.model.handle_command(ShellCommand::Preferences, self.sender);
    }
}
