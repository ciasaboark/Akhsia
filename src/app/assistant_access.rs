//! What the main window lets the tools of the AI assistant reach.

use relm4::ComponentSender;
use relm4::gtk::prelude::GtkWindowExt;
use serde_json::{Value, json};

use super::{AppInput, AppModel};
use crate::assistant::tools::{AppAccess, JobFacts, Link, Pending, Screen, TemplateFacts, hide_folders};
use crate::assistant::window_tools::{Errand, WindowTools};
use crate::state::{AppState, OpenReportState};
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
        edit(report);
        self.model.sync_shell_state();
        self.model.sync_accelerators();
        Ok(())
    }

    fn templates(&self) -> Vec<TemplateFacts> {
        let Ok(catalog) = crate::template_catalog::current() else { return Vec::new() };
        let open = crate::ui::template_editor_window::open_template_ids();
        catalog
            .list()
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
                    self.model.state.active_report_id = Some(report_id);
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
