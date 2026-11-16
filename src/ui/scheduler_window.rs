//! Independent scheduler window showing definitions and cancellable pending work.

use adw::prelude::*;
use relm4::gtk::{self, glib};

use crate::application_services::SharedDatabase;
use crate::scheduler::QueuePriority;
use std::rc::Rc;

/// Weak widget references let pending database work finish after the window closes.
#[derive(Clone)]
struct SchedulerView {
    window: glib::WeakRef<gtk::ApplicationWindow>,
    jobs: glib::WeakRef<gtk::ListBox>,
    queue: glib::WeakRef<gtk::ListBox>,
    history: glib::WeakRef<gtk::ListBox>,
    message: glib::WeakRef<gtk::Label>,
    database: SharedDatabase,
    control: crate::scheduler::manager::SchedulerControl,
    enable: Rc<dyn Fn()>,
}

/// Restores the existing window or creates a non-transient application window.
pub(crate) fn show(
    database: SharedDatabase,
    control: crate::scheduler::manager::SchedulerControl,
    enable: impl Fn() + 'static,
) {
    let application = relm4::main_application();
    if let Some(window) = application
        .windows()
        .into_iter()
        .find(|window| window.widget_name() == "akhsia-scheduled-jobs")
    {
        window.present();
        return;
    }
    let window = gtk::ApplicationWindow::builder()
        .application(&application)
        .title("Scheduled Jobs")
        .default_width(800)
        .default_height(600)
        .build();
    window.set_widget_name("akhsia-scheduled-jobs");
    let content = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_show_start_title_buttons(false);
    header.set_show_end_title_buttons(false);
    let new = gtk::Button::with_label("New Schedule");
    new.add_css_class("suggested-action");
    content.add_top_bar(&header);
    let tabs = adw::ViewStack::new();
    let switcher = adw::ViewSwitcher::builder()
        .stack(&tabs)
        .policy(adw::ViewSwitcherPolicy::Wide)
        .halign(gtk::Align::Center)
        .build();
    content.add_top_bar(&switcher);
    let (jobs, jobs_actions) =
        list_page(&tabs, "schedules", "Schedules", "appointment-soon-symbolic");
    jobs_actions.append(&new);
    let (queue, queue_actions) = list_page(&tabs, "queue", "Queue", "view-list-symbolic");
    let (history, history_actions) =
        list_page(&tabs, "history", "History", "document-open-recent-symbolic");
    content.set_content(Some(&tabs));
    let message = gtk::Label::new(None);
    message.set_wrap(true);
    message.set_margin_bottom(12);
    content.add_bottom_bar(&message);
    window.set_child(Some(&content));
    let view = SchedulerView {
        window: window.downgrade(),
        jobs: jobs.downgrade(),
        queue: queue.downgrade(),
        history: history.downgrade(),
        message: message.downgrade(),
        database,
        control,
        enable: Rc::new(enable),
    };
    for actions in [&jobs_actions, &queue_actions, &history_actions] {
        let refresh = gtk::Button::with_label("Refresh");
        actions.append(&refresh);
        refresh.connect_clicked({
            let view = view.clone();
            move |_| view.refresh()
        });
    }
    new.connect_clicked({
        let view = view.clone();
        move |_| view.edit(None)
    });
    view.refresh();
    // Queue changes should appear without requiring the user to reopen the window.
    glib::timeout_add_seconds_local(5, move || {
        if view.window.upgrade().is_none() {
            return glib::ControlFlow::Break;
        }
        view.refresh();
        glib::ControlFlow::Continue
    });
    window.present();
}

/// Gives each tab a scrolling body while keeping the window header fixed.
fn list_page(
    tabs: &adw::ViewStack,
    name: &str,
    title: &str,
    icon: &str,
) -> (gtk::ListBox, gtk::Box) {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_margin_start(24);
    actions.set_margin_end(24);
    actions.set_margin_top(12);
    actions.set_margin_bottom(12);
    panel.append(&actions);
    let page = adw::PreferencesPage::new();
    page.set_vexpand(true);
    let group = adw::PreferencesGroup::builder().title(title).build();
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    group.add(&list);
    page.add(&group);
    panel.append(&page);
    tabs.add_titled_with_icon(&panel, Some(name), title, icon);
    (list, actions)
}

impl SchedulerView {
    /// Fetches both lists together; a database error is displayed instead of an empty list.
    fn refresh(&self) {
        let view = self.clone();
        let database = self.database.clone();
        glib::spawn_future_local(async move {
            let result = relm4::spawn(async move {
                let database = database.lock().await;
                let jobs = database.jobs().await?;
                let queue = database.queued().await.map_err(|e| e.to_string())?;
                let history = database.history().await?;
                Ok::<_, String>((jobs, queue, history))
            })
            .await;
            let (Some(jobs_box), Some(queue_box), Some(message)) = (
                view.jobs.upgrade(),
                view.queue.upgrade(),
                view.message.upgrade(),
            ) else {
                return;
            };
            match result {
                Ok(Ok((jobs, queue, history))) => {
                    clear(&jobs_box);
                    clear(&queue_box);
                    message.set_text("");
                    if jobs.is_empty() {
                        jobs_box.append(&gtk::Label::new(Some("No scheduled reports.")));
                    }
                    for job in jobs {
                        let row = adw::ActionRow::new();
                        row.set_use_markup(false);
                        row.set_title(&job.name);
                        let last_run = job
                            .last_run_at
                            .and_then(|at| glib::DateTime::from_unix_utc(at).ok())
                            .and_then(|date| date.to_local().ok())
                            .and_then(|date| date.format("%c").ok())
                            .map(|text| text.to_string())
                            .unwrap_or_else(|| "Never".into());
                        let schedule = serde_json::from_str::<
                            crate::scheduler::configuration::JobConfiguration,
                        >(&job.configuration_json)
                        .ok();
                        let description = schedule
                            .as_ref()
                            .and_then(|configuration| configuration.schedule.description().ok())
                            .unwrap_or_else(|| "Run options need attention".into());
                        let next = schedule
                            .as_ref()
                            .and_then(|configuration| {
                                configuration.schedule.next_after(now()).ok().flatten()
                            })
                            .map(display_time)
                            .unwrap_or_else(|| "None".into());
                        let label = gtk::Label::new(Some(&format!(
                            "{} · Last run: {}\n{} · Next: {}\nLast result: {}",
                            if job.enabled { "Enabled" } else { "Disabled" },
                            last_run,
                            description,
                            next,
                            job.last_status.as_deref().unwrap_or("Never run")
                        )));
                        label.set_wrap(true);
                        label.set_xalign(0.0);
                        label.set_hexpand(true);
                        row.set_subtitle(&label.text());
                        view.job_actions(&row, &job);
                        let toggle =
                            gtk::Button::with_label(if job.enabled { "Disable" } else { "Enable" });
                        let database = view.database.clone();
                        let updated = view.clone();
                        toggle.connect_clicked(move |button| {
                            button.set_sensitive(false);
                            let database = database.clone();
                            let updated = updated.clone();
                            let id = job.id.clone();
                            glib::spawn_future_local(async move {
                                let result = relm4::spawn(async move {
                                    database
                                        .lock()
                                        .await
                                        .set_job_enabled(&id, !job.enabled, now())
                                        .await
                                })
                                .await;
                                updated.finish(result);
                            });
                        });
                        row.add_suffix(&toggle);
                        toggle.set_valign(gtk::Align::Center);
                        let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
                        card.append(&row);
                        if let Some(configuration) = schedule
                            .and_then(|configuration| configuration.output.file_options().ok())
                        {
                            card.append(&output_row(
                                &configuration.folder,
                                &configuration.filename,
                                job.last_outputs_json.as_deref(),
                            ));
                        }
                        jobs_box.append(&card);
                    }
                    if queue.is_empty() {
                        queue_box.append(&gtk::Label::new(Some("No queued jobs.")));
                    }
                    for occurrence in queue {
                        let row = adw::ActionRow::new();
                        row.set_use_markup(false);
                        row.set_title(&occurrence.job_name);
                        let label = gtk::Label::new(Some(&format!(
                            "{} · {}",
                            display_time(occurrence.scheduled_at),
                            match occurrence.priority {
                                QueuePriority::Due => "Scheduled run",
                                QueuePriority::CatchUp => "Catch-up run",
                                QueuePriority::Manual => "Run Now",
                            }
                        )));
                        label.set_xalign(0.0);
                        label.set_hexpand(true);
                        row.set_subtitle(&label.text());
                        let cancel = gtk::Button::with_label("Cancel");
                        let database = view.database.clone();
                        let updated = view.clone();
                        cancel.connect_clicked(move |button| {
                            button.set_sensitive(false);
                            let database = database.clone();
                            let updated = updated.clone();
                            let id = occurrence.run_id.clone();
                            glib::spawn_future_local(async move {
                                let result = relm4::spawn(async move {
                                    database
                                        .lock()
                                        .await
                                        .cancel_queued(&id, now())
                                        .await
                                        .map_err(|e| e.to_string())
                                        .and_then(|cancelled| if cancelled { Ok(()) } else { Err("This job has already started. Cancel it from History.".into()) })
                                })
                                .await;
                                updated.finish(result);
                            });
                        });
                        row.add_suffix(&cancel);
                        cancel.set_valign(gtk::Align::Center);
                        queue_box.append(&row);
                    }
                    view.render_history(history);
                }
                Ok(Err(error)) => message.set_text(&error),
                Err(error) => message.set_text(&format!("Unable to load schedules: {error}")),
            }
        });
    }

    /// Opens the same run-options workflow for new jobs and edits/replacement of existing jobs.
    fn edit(&self, job: Option<crate::application_database::jobs::Model>) {
        let view = self.clone();
        let database = self.database.clone();
        glib::spawn_future_local(async move {
            let Some(window) = view.window.upgrade() else {
                return;
            };
            let existing = if let Some(job) = job {
                let path = database.lock().await.snapshot_path(&job.snapshot_id);
                match path {
                    Ok(path) => Some((job, path)),
                    Err(error) => {
                        if let Some(message) = view.message.upgrade() {
                            message.set_text(&error);
                        }
                        return;
                    }
                }
            } else {
                None
            };
            super::scheduler_editor::show(&window, database, existing, move || view.after_saved());
        });
    }

    /// Offers to enable automatic scheduling only after a complete schedule has been saved.
    fn after_saved(&self) {
        self.refresh();
        let enabled = crate::app_settings::PreferenceStore::open()
            .map(|store| store.settings().scheduler.enabled);
        if !matches!(enabled, Ok(false)) {
            return;
        }
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let view = self.clone();
        let dialog = crate::ui::confirmation_dialog::build_confirmation(
            Some(window.upcast_ref()),
            "Enable the scheduler?",
            "The schedule is saved. Enable the scheduler to run reports automatically whenever Akhsia is running.",
            "Enable Scheduler",
            false,
            move || (view.enable)(),
            || {},
        );
        dialog.alert.present();
    }

    /// Adds explicit run, run-options, and irreversible schedule deletion actions.
    fn job_actions(&self, row: &adw::ActionRow, job: &crate::application_database::jobs::Model) {
        let actions = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let run = gtk::Button::with_label("Run Now");
        let edit = gtk::Button::with_label("Set Run Options / Edit");
        let delete = gtk::Button::with_label("Delete");
        delete.add_css_class("destructive-action");
        actions.append(&run);
        actions.append(&edit);
        actions.append(&delete);
        row.add_suffix(&actions);
        actions.set_valign(gtk::Align::Center);
        run.connect_clicked({
            let view = self.clone();
            let id = job.id.clone();
            move |button| {
                button.set_sensitive(false);
                let view = view.clone();
                let id = id.clone();
                let database = view.database.clone();
                glib::spawn_future_local(async move {
                    let result =
                        relm4::spawn(
                            async move { database.lock().await.run_now(&id, now()).await },
                        )
                        .await;
                    view.finish(result);
                });
            }
        });
        edit.connect_clicked({
            let view = self.clone();
            let job = job.clone();
            move |_| view.edit(Some(job.clone()))
        });
        delete.connect_clicked({
            let view = self.clone();
            let job = job.clone();
            move |_| {
                let Some(window) = view.window.upgrade() else {
                    return;
                };
                let view = view.clone();
                let id = job.id.clone();
                let dialog = crate::ui::confirmation_dialog::build_delete_dialog(
                    "schedule",
                    &job.name,
                    move || {
                        let view = view.clone();
                        let id = id.clone();
                        let database = view.database.clone();
                        glib::spawn_future_local(async move {
                            let result = relm4::spawn(async move {
                                database.lock().await.delete_job(&id, now()).await
                            })
                            .await;
                            view.finish(result);
                        });
                    },
                );
                dialog.window.set_transient_for(Some(&window));
                dialog.alert.present();
            }
        });
    }

    /// Shows actual resolved prompts and results, with active-run cancellation and reveal actions.
    fn render_history(&self, records: Vec<crate::application_database::runs::RunRecord>) {
        let Some(history) = self.history.upgrade() else {
            return;
        };
        clear(&history);
        if records.is_empty() {
            history.append(&gtk::Label::new(Some("No job history.")));
        }
        for record in records {
            let row = adw::ActionRow::new();
            row.set_use_markup(false);
            row.set_title(&record.job_name);
            let text = gtk::Label::new(Some(&format!(
                "{}\nScheduled: {}\n{}\nPrompt values: {}",
                record.status,
                display_time(record.scheduled_at),
                record.result.as_deref().unwrap_or("Running…"),
                record.prompt_values_json.as_deref().unwrap_or("None")
            )));
            text.set_xalign(0.0);
            text.set_hexpand(true);
            text.set_wrap(true);
            text.set_selectable(true);
            row.set_subtitle(&text.text());
            row.set_subtitle_selectable(true);
            if record.status == "running" {
                let spinner = gtk::Spinner::new();
                spinner.start();
                row.add_suffix(&spinner);
                let cancel = gtk::Button::with_label("Cancel Run");
                let control = self.control.clone();
                let id = record.id.clone();
                cancel.connect_clicked(move |button| {
                    control.cancel(&id);
                    button.set_sensitive(false);
                    button.set_label("Cancelling…");
                });
                row.add_suffix(&cancel);
                cancel.set_valign(gtk::Align::Center);
            } else if record
                .outputs_json
                .as_deref()
                .is_some_and(|json| json != "[]")
            {
                use glib::variant::ToVariant;
                let reveal = gtk::Button::with_label("Show in Folder");
                reveal.set_action_name(Some("app.reveal-scheduled-output"));
                reveal.set_action_target_value(Some(&record.id.to_variant()));
                row.add_suffix(&reveal);
                reveal.set_valign(gtk::Align::Center);
            }
            history.append(&row);
        }
    }

    /// Refreshes after an edit or displays a background error without losing existing rows.
    fn finish(&self, result: Result<Result<(), String>, relm4::tokio::task::JoinError>) {
        match result {
            Ok(Ok(())) => self.refresh(),
            error => {
                if let Some(message) = self.message.upgrade() {
                    message.set_text(&match error {
                        Ok(Err(error)) => error,
                        Err(error) => error.to_string(),
                        _ => unreachable!(),
                    });
                }
            }
        }
    }
}

/// Displays a bounded output path; revealing prefers the latest existing successful export.
fn output_row(folder: &std::path::Path, filename: &str, outputs: Option<&str>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_margin_start(12);
    row.set_margin_end(12);
    row.set_margin_bottom(12);
    row.append(&gtk::Label::new(Some("Output:")));
    let path = folder.join(filename).to_string_lossy().into_owned();
    let value = gtk::Label::new(Some(&path));
    value.set_xalign(0.0);
    value.set_hexpand(true);
    value.set_width_chars(1);
    value.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    value.set_tooltip_text(Some(&path));
    row.append(&value);
    let reveal = gtk::Button::from_icon_name("folder-open-symbolic");
    reveal.add_css_class("flat");
    reveal.set_tooltip_text(Some(
        "Reveal the most recent export, or open the export folder",
    ));
    let folder = folder.to_path_buf();
    let outputs = outputs
        .and_then(|json| serde_json::from_str::<Vec<std::path::PathBuf>>(json).ok())
        .unwrap_or_default();
    reveal.connect_clicked(move |_| {
        // Recheck at click time: a file may have been moved since the last refresh.
        if let Some(target) = reveal_target(&folder, &outputs) {
            if target.is_file() {
                showfile::show_path_in_file_manager(&target);
            } else {
                // Revealing a directory would select it in its parent. The
                // fallback should open the export directory itself instead.
                gtk::gio::AppInfo::launch_default_for_uri_async(
                    &gtk::gio::File::for_path(&target).uri(),
                    None::<&gtk::gio::AppLaunchContext>,
                    None::<&gtk::gio::Cancellable>,
                    |result| {
                        if let Err(error) = result {
                            log::warn!("Unable to open scheduled export folder: {error}");
                        }
                    },
                );
            }
        }
    });
    row.append(&reveal);
    row
}

/// Falls back to the configured folder when no previous output remains on disk.
fn reveal_target(
    folder: &std::path::Path,
    outputs: &[std::path::PathBuf],
) -> Option<std::path::PathBuf> {
    outputs
        .iter()
        .find(|path| path.is_file())
        .cloned()
        .or_else(|| folder.is_dir().then(|| folder.to_path_buf()))
}

#[cfg(test)]
mod tests {
    /// Reveal must tolerate moved/deleted exports and prefer the configured folder as fallback.
    #[test]
    fn output_reveal_prefers_existing_file_and_falls_back_to_folder() {
        let folder = std::env::temp_dir().join(format!("akhsia-reveal-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&folder).unwrap();
        let output = folder.join("latest.csv");
        std::fs::write(&output, b"data").unwrap();
        assert_eq!(
            super::reveal_target(&folder, &[output.clone()]),
            Some(output.clone())
        );
        // Removal after rendering is normal: recheck at click time rather than
        // caching existence, and still give the user access to the destination.
        std::fs::remove_file(&output).unwrap();
        assert_eq!(
            super::reveal_target(&folder, &[output]),
            Some(folder.clone())
        );
        assert_eq!(super::reveal_target(&folder, &[]), Some(folder.clone()));
        std::fs::remove_dir(&folder).unwrap();
        assert_eq!(super::reveal_target(&folder, &[]), None);
    }
}

/// Removes old rows before publishing a successfully fetched replacement list.
fn clear(list: &gtk::ListBox) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
}

/// Returns UTC seconds, matching database occurrence and checkpoint units.
fn now() -> i64 {
    glib::DateTime::now_utc()
        .expect("The system must provide a valid current time")
        .to_unix()
}

/// Displays occurrence instants in the user's current timezone.
fn display_time(at: i64) -> String {
    glib::DateTime::from_unix_utc(at)
        .ok()
        .and_then(|date| date.to_local().ok())
        .and_then(|date| date.format("%c").ok())
        .map(|text| text.to_string())
        .unwrap_or_else(|| "Invalid scheduled time".into())
}
