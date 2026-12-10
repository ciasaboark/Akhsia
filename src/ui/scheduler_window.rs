//! Independent scheduler window showing definitions and cancellable pending work.

use adw::prelude::*;
use relm4::gtk::{self, glib};

use crate::application_services::SharedDatabase;
use crate::scheduler::QueuePriority;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// Weak widget references let pending database work finish after the window closes.
#[derive(Clone)]
struct SchedulerView {
    window: glib::WeakRef<gtk::ApplicationWindow>,
    jobs: glib::WeakRef<gtk::ListBox>,
    details: glib::WeakRef<gtk::Box>,
    definitions: Rc<RefCell<Vec<crate::application_database::jobs::Model>>>,
    columns: Rc<Vec<gtk::SizeGroup>>,
    selected: Rc<RefCell<Option<String>>>,
    tabs: glib::WeakRef<adw::ViewStack>,
    history_search: Rc<RefCell<crate::application_database::history_search::HistorySearch>>,
    history_generation: Rc<Cell<u64>>,
    history_valid: Rc<Cell<bool>>,
    history_scope: Rc<RefCell<Option<(String, String)>>>,
    search_entry: gtk::SearchEntry,
    search_chip: gtk::Button,
    search_row: gtk::Box,
    search_error: gtk::Label,
    history_cursor: Rc<RefCell<Option<(i64, String)>>>,
    history_scroll_connected: Rc<Cell<bool>>,
    history_loading: Rc<Cell<bool>>,
    history_end: Rc<Cell<bool>>,
    history_records: Rc<RefCell<Vec<crate::application_database::runs::RunRecord>>>,
    queue: glib::WeakRef<gtk::ListBox>,
    upcoming: glib::WeakRef<gtk::ListBox>,
    history: glib::WeakRef<gtk::ListBox>,
    history_columns: Rc<Vec<gtk::SizeGroup>>,
    message: glib::WeakRef<gtk::Label>,
    database: SharedDatabase,
    control: crate::scheduler::manager::SchedulerControl,
    enable: Rc<dyn Fn()>,
    refreshing: Rc<Cell<bool>>,
    queue_signature: Rc<RefCell<String>>,
    upcoming_signature: Rc<RefCell<Vec<(i64, String, i64, String)>>>,
    active_columns: Rc<Vec<gtk::SizeGroup>>,
    upcoming_columns: Rc<Vec<gtk::SizeGroup>>,
    cancelled_upcoming: Rc<RefCell<std::collections::HashSet<(String, i64, i64)>>>,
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
        .default_width(1040)
        .default_height(840)
        .build();
    window.set_widget_name("akhsia-scheduled-jobs");
    // Modal scheduler children must block this window family only, rather
    // than every application window in GTK's default window group.
    gtk::WindowGroup::new().add_window(&window);
    let content = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    window.set_titlebar(Some(&header));
    let new = gtk::Button::with_label("New Schedule");
    new.add_css_class("suggested-action");
    let tabs = adw::ViewStack::new();
    let switcher = adw::ViewSwitcher::builder()
        .stack(&tabs)
        .policy(adw::ViewSwitcherPolicy::Wide)
        .halign(gtk::Align::Center)
        .build();
    super::scheduler_editor::install_tab_strip_style();
    let strip = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    strip.add_css_class("schedule-tab-strip");
    switcher.set_hexpand(true);
    switcher.set_margin_top(8);
    switcher.set_margin_bottom(8);
    let strip_center = gtk::CenterBox::new();
    strip_center.set_hexpand(true);
    strip_center.set_center_widget(Some(&switcher));
    let search_button = gtk::ToggleButton::new();
    search_button.set_icon_name("system-search-symbolic");
    search_button.set_tooltip_text(Some("Search history"));
    search_button.set_margin_end(12);
    search_button.set_valign(gtk::Align::Center);
    search_button.set_visible(false);
    strip_center.set_end_widget(Some(&search_button));
    strip.append(&strip_center);
    content.add_top_bar(&strip);
    let columns = Rc::new((0..6).map(|_| gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal)).collect::<Vec<_>>());
    let (jobs, jobs_actions, details) = schedule_page(&tabs, &columns);
    jobs_actions.set_halign(gtk::Align::End);
    jobs_actions.append(&new);
    let active_columns = Rc::new((0..5).map(|_| gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal)).collect::<Vec<_>>());
    let upcoming_columns = Rc::new((0..4).map(|_| gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal)).collect::<Vec<_>>());
    let (queue, upcoming) = jobs_page(&tabs, &active_columns, &upcoming_columns);
    let history_columns = Rc::new((0..5).map(|_| gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal)).collect::<Vec<_>>());
    let (history, _history_actions) =
        list_page(&tabs, "history", "History", "document-open-recent-symbolic", &history_columns);
    let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    search_row.set_halign(gtk::Align::Center);
    search_row.set_hexpand(true);
    // The row itself stays visible and only its children come and go. `is_visible()` is false
    // for any widget inside a hidden parent, so a hidden row could never learn that its
    // entry had been shown. An empty row takes no space.
    search_row.set_visible(true);
    let search_chip = gtk::Button::new();
    search_chip.set_visible(false);
    search_row.append(&search_chip);
    let search_entry = gtk::SearchEntry::new();
    search_entry.set_placeholder_text(Some("Search history…"));
    search_entry.set_tooltip_text(Some("Search all fields, or use name:, report:, status:, result:. Quote phrases with double quotes."));
    search_entry.set_width_chars(32);
    search_entry.set_visible(false);
    search_row.append(&search_entry);
    let search_panel = gtk::Box::new(gtk::Orientation::Vertical, 4);
    search_panel.set_hexpand(true);
    search_panel.append(&search_row);
    let search_error = gtk::Label::new(None);
    search_error.add_css_class("error");
    search_error.set_wrap(true);
    search_error.set_visible(false);
    search_panel.append(&search_error);
    _history_actions.append(&search_panel);
    content.set_content(Some(&tabs));
    let message = gtk::Label::new(None);
    message.set_wrap(true);
    message.set_margin_bottom(12);
    content.add_bottom_bar(&message);
    window.set_child(Some(&content));
    let view = SchedulerView {
        window: window.downgrade(),
        jobs: jobs.downgrade(),
        details: details.downgrade(),
        definitions: Rc::new(RefCell::new(Vec::new())),
        columns,
        selected: Rc::new(RefCell::new(None)),
        tabs: tabs.downgrade(),
        history_search: Rc::new(RefCell::new(Default::default())),
        history_generation: Rc::new(Cell::new(0)),
        history_valid: Rc::new(Cell::new(true)),
        history_scope: Rc::new(RefCell::new(None)),
        search_entry: search_entry.clone(), search_chip: search_chip.clone(),
        search_row: search_row.clone(), search_error: search_error.clone(),
        history_cursor: Rc::new(RefCell::new(None)),
        history_scroll_connected: Rc::new(Cell::new(false)),
        history_loading: Rc::new(Cell::new(false)),
        history_end: Rc::new(Cell::new(false)),
        history_records: Rc::new(RefCell::new(Vec::new())),
        queue: queue.downgrade(),
        upcoming: upcoming.downgrade(),
        history: history.downgrade(),
        history_columns,
        message: message.downgrade(),
        database,
        control,
        enable: Rc::new(enable),
        refreshing: Rc::new(Cell::new(false)),
        queue_signature: Rc::new(RefCell::new(String::new())),
        upcoming_signature: Rc::new(RefCell::new(Vec::new())),
        active_columns, upcoming_columns,
        cancelled_upcoming: Rc::new(RefCell::new(std::collections::HashSet::new())),
    };
    tabs.connect_visible_child_name_notify({
        let search_button = search_button.clone();
        move |tabs| search_button.set_visible(tabs.visible_child_name().as_deref() == Some("history"))
    });
    search_button.connect_toggled({
        let view = view.clone();
        move |button| {
            view.search_entry.set_visible(button.is_active());
            view.update_search_chip();
            if button.is_active() { view.search_entry.grab_focus(); }
            else { view.search_entry.set_text(""); view.apply_history_search(); }
        }
    });
    search_entry.connect_search_changed({ let view = view.clone(); move |_| view.apply_history_search() });
    search_chip.connect_clicked({ let view = view.clone(); move |_| {
        *view.history_scope.borrow_mut() = None;
        view.update_search_chip(); view.apply_history_search();
    }});
    jobs.connect_row_selected({
        let view = view.clone();
        move |_, row| {
            if let Some(row) = row {
                *view.selected.borrow_mut() = Some(row.widget_name().to_string());
                view.render_details();
            }
        }
    });
    new.connect_clicked({
        let view = view.clone();
        move |_| view.edit(None)
    });
    view.refresh();
    // Upcoming times depend on the clock, even when database work delays a
    // refresh. Recalculate from the last loaded definitions independently.
    glib::timeout_add_seconds_local(1, {
        let view = view.clone();
        move || {
            if view.window.upgrade().is_none() {
                return glib::ControlFlow::Break;
            }
            view.render_upcoming(&view.definitions.borrow());
            glib::ControlFlow::Continue
        }
    });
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
    columns: &[gtk::SizeGroup],
) -> (gtk::ListBox, gtk::Box) {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_margin_start(24);
    actions.set_margin_end(24);
    actions.set_margin_top(12);
    actions.set_margin_bottom(12);
    panel.append(&actions);
    panel.set_margin_start(24);
    panel.set_margin_end(24);
    panel.set_margin_bottom(24);
    let header = gtk::Grid::builder().column_spacing(12).margin_start(14).margin_end(14).margin_bottom(8).build();
    for (column, title) in ["Schedule Name", "Status", "Job End Time", "Results", "Actions"].iter().enumerate() {
        let label = history_cell(title, column);
        label.add_css_class("heading");
        columns[column].add_widget(&label);
        header.attach(&label, column as i32, 0, 1, 1);
    }
    panel.append(&header);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    list.set_vexpand(true);
    let text = if name == "history" {
        "No job history available"
    } else {
        "No active jobs"
    };
    list.set_placeholder(Some(&empty_state(icon, text)));
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&list)
        .build();
    style_scrolling_card(&scroll, &list);
    panel.append(&scroll);
    tabs.add_titled_with_icon(&panel, Some(name), title, icon);
    (list, actions)
}

impl SchedulerView {
    /// Keeps the exact schedule scope visible independently of the optional text search.
    fn update_search_chip(&self) {
        let scope = self.history_scope.borrow();
        self.search_chip.set_visible(scope.is_some());
        if let Some((_, name)) = scope.as_ref() {
            let limit = if self.search_entry.is_visible() { 20 } else { 30 };
            let caption = if name.chars().count() > limit { format!("{}...", name.chars().take(limit).collect::<String>()) } else { name.clone() };
            self.search_chip.set_label(&format!("Schedule: {caption} Ã—"));
            self.search_chip.set_tooltip_text(Some(&format!("{name} — remove schedule filter")));
        }
    }

    /// Starts a fresh filtered page and invalidates asynchronous responses for the previous search.
    fn apply_history_search(&self) {
        let parsed = crate::application_database::history_search::HistorySearch::parse(
            &self.search_entry.text(), self.history_scope.borrow().as_ref().map(|(id, _)| id.clone()));
        self.history_generation.set(self.history_generation.get().wrapping_add(1));
        self.history_loading.set(false);
        self.history_end.set(false);
        self.history_records.borrow_mut().clear();
        *self.history_cursor.borrow_mut() = None;
        if let Some(list) = self.history.upgrade() { merge_rows(&list, &[]); }
        match parsed {
            Ok(search) => {
                *self.history_search.borrow_mut() = search;
                self.history_valid.set(true);
                self.search_error.set_visible(false);
                if let Some(list) = self.history.upgrade() {
                    let filtered = self.history_scope.borrow().is_some() || !self.search_entry.text().trim().is_empty();
                    list.set_placeholder(Some(&empty_state("document-open-recent-symbolic", if filtered { "No matching job history" } else { "No job history available" })));
                }
                self.refresh();
            }
            Err(error) => {
                self.history_valid.set(false);
                self.search_error.set_text(&error);
                self.search_error.set_visible(true);
                if let Some(list) = self.history.upgrade() {
                    list.set_placeholder(Some(&empty_state("system-search-symbolic", "Correct the search above")));
                }
            }
        }
    }

    /// Lists occurrences in the next 24 absolute hours without dispatching or queuing them.
    fn render_upcoming(&self, jobs: &[crate::application_database::jobs::Model]) {
        let Some(list) = self.upcoming.upgrade() else {
            return;
        };
        let mut rows = Vec::new();
        let start = now();
        let end = start.saturating_add(86400);
        for job in jobs.iter().filter(|job| job.enabled) {
            let Ok(config) = serde_json::from_str::<
                crate::scheduler::configuration::JobConfiguration,
            >(&job.configuration_json) else {
                continue;
            };
            let mut cursor = start;
            // Five-field cron and supported intervals cannot have more than
            // 1,440 minute-resolution occurrences in a 24-hour window.
            for _ in 0..1440 {
                let Ok(Some(at)) = config.schedule.next_after(cursor) else {
                    break;
                };
                if at > end || at <= cursor {
                    break;
                }
                if !self.cancelled_upcoming.borrow().contains(&(job.id.clone(), job.revision, at)) {
                    rows.push((at, job.id.clone(), job.revision, job.name.clone()));
                }
                cursor = at;
            }
        }
        rows.sort();
        if *self.upcoming_signature.borrow() == rows { return; }
        *self.upcoming_signature.borrow_mut() = rows.clone();
        let mut retained = Vec::new();
        for (at, id, revision, name) in rows {
            let key = format!("{at}:{id}:{revision}");
            if let Some(row) = find_row(&list, &key) { retained.push(row); continue; }
            let cancel = gtk::Button::with_label("Cancel");
            cancel.set_tooltip_text(Some("Cancel this occurrence without disabling the schedule"));
            cancel.connect_clicked({
                let view = self.clone();
                move |button| {
                    button.set_sensitive(false);
                    let view = view.clone(); let id = id.clone(); let database = view.database.clone();
                    glib::spawn_future_local(async move {
                        let result = relm4::spawn(async move { database.lock().await.cancel_upcoming(&id, revision, at, now()).await }).await;
                        view.finish(result);
                    });
                }
            });
            let row = job_table_row(&name, "Upcoming", &[Some(at)], &cancel, &self.upcoming_columns);
            row.set_widget_name(&key); retained.push(row);
        }
        merge_rows(&list, &retained);
    }

    /// Fetches both lists together; a database error is displayed instead of an empty list.
    fn refresh(&self) {
        if self.refreshing.replace(true) { return; }
        let view = self.clone();
        let database = self.database.clone();
        let search = self.history_search.borrow().clone();
        let generation = self.history_generation.get();
        let history_limit = self.history_records.borrow().len().max(200) as u64;
        glib::spawn_future_local(async move {
            let result = relm4::spawn(async move {
                let database = database.lock().await;
                let jobs = database.jobs().await?;
                let queue = database.active_runs().await?;
                let cancelled = database.cancelled_upcoming(now()).await?;
                let history = database.search_history(&search, None, history_limit).await?;
                Ok::<_, String>((jobs, queue, history, cancelled))
            })
            .await;
            view.refreshing.set(false);
            let (Some(jobs_box), Some(queue_box), Some(message)) = (
                view.jobs.upgrade(),
                view.queue.upgrade(),
                view.message.upgrade(),
            ) else {
                return;
            };
            match result {
                Ok(Ok((jobs, queue, history, cancelled))) => {
                    *view.cancelled_upcoming.borrow_mut() = cancelled.into_iter().map(|run| (run.job_id, run.revision, run.scheduled_at)).collect();
                    let signature = format!("{queue:?}");
                    let queue_changed = *view.queue_signature.borrow() != signature;
                    *view.queue_signature.borrow_mut() = signature;
                    let mut active_rows = Vec::new();
                    message.set_text("");
                    view.render_upcoming(&jobs);
                    view.render_jobs(jobs);
                    // Cascaded history is absent from new pages; also discard
                    // retained older pages belonging to deleted schedules.
                    view.history_records.borrow_mut().retain(|record| view.definitions.borrow().iter().any(|job| job.id == record.job_id));
                    if queue_changed {
                    for record in queue {
                        let key = format!("active:{record:?}");
                        if let Some(row) = find_row(&queue_box, &key) { active_rows.push(row); continue; }
                        let cancel = gtk::Button::with_label("Cancel");
                        cancel.connect_clicked({
                            let view = view.clone(); let id = record.id.clone(); let running = record.status == "running";
                            move |button| {
                                button.set_sensitive(false);
                                if running { view.control.cancel(&id); return; }
                                let view = view.clone(); let id = id.clone(); let database = view.database.clone();
                                glib::spawn_future_local(async move {
                                    let result = relm4::spawn(async move { database.lock().await.cancel_queued(&id, now()).await.map_err(|error| error.to_string()).and_then(|cancelled| if cancelled { Ok(()) } else { Err("This job has started. Cancel it from Active Jobs.".into()) }) }).await;
                                    view.finish(result);
                                });
                            }
                        });
                        let row = job_table_row(&record.job_name, if record.status == "running" { "Running" } else { "Queued" }, &[record.enqueued_at, record.started_at], &cancel, &view.active_columns);
                        row.set_widget_name(&key); active_rows.push(row);
                    }
                    merge_rows(&queue_box, &active_rows);
                    }
                    if generation == view.history_generation.get() && view.history_valid.get()
                        && view.history_records.borrow().len() <= history_limit as usize {
                        // Refresh the complete loaded range so records that no longer
                        // match (for example status:running) disappear without stale cache entries.
                        view.history_records.borrow_mut().retain(|old| history.iter().any(|new| new.id == old.id));
                        view.render_history(history);
                    }
                }
                Ok(Err(error)) => message.set_text(&error),
                Err(error) => message.set_text(&format!("Unable to load schedules: {error}")),
            }
            if generation != view.history_generation.get() && view.history_valid.get() { view.refresh(); }
        });
    }

    /// Publishes compact schedule rows while retaining selection across periodic refreshes.
    fn render_jobs(&self, jobs: Vec<crate::application_database::jobs::Model>) {
        let Some(list) = self.jobs.upgrade() else {
            return;
        };
        let previous = self.definitions.borrow().clone();
        // The scheduler moves `checkpoint_at` forward on every tick. Nothing on screen shows it,
        // so a change to it alone must not rebuild the rows: that would close any open
        // row menu every refresh.
        if previous.len() == jobs.len() && previous.iter().zip(&jobs).all(|(old, new)| same_job(old, new)) {
            *self.definitions.borrow_mut() = jobs;
            return;
        }
        *self.definitions.borrow_mut() = jobs.clone();
        let scroll = list
            .ancestor(gtk::ScrolledWindow::static_type())
            .and_then(|widget| widget.downcast::<gtk::ScrolledWindow>().ok());
        let scroll_value = scroll.as_ref().map(|scroll| scroll.vadjustment().value());
        let mut retained = Vec::new();
        let wanted = self.selected.borrow().clone();
        let mut selected = None;
        for job in jobs {
            if previous.iter().any(|old| same_job(old, &job)) {
                if let Some(row) = find_row(&list, &job.id) {
                    if wanted.as_deref() == Some(&job.id) { selected = Some(row.clone()); }
                    retained.push(row);
                    continue;
                }
            }
            let row = gtk::ListBoxRow::new();
            row.set_widget_name(&job.id);
            let grid = gtk::Grid::builder()
                .column_homogeneous(false)
                .column_spacing(12)
                .margin_start(12)
                .margin_end(12)
                .margin_top(10)
                .margin_bottom(10)
                .build();
            let config = serde_json::from_str::<crate::scheduler::configuration::JobConfiguration>(
                &job.configuration_json,
            )
            .ok();
            let schedule = config
                .as_ref()
                .and_then(|c| c.schedule.description().ok())
                .unwrap_or_else(|| "Run options need attention".into());
            let next = if job.enabled {
                config
                    .as_ref()
                    .and_then(|c| c.schedule.next_after(now()).ok().flatten())
                    .map(short_time)
                    .unwrap_or_else(|| "None".into())
            } else {
                "Disabled".into()
            };
            for (column, text) in [&job.name, &schedule, &next].into_iter().enumerate() {
                let label = table_label(text);
                if column == 0 { label.set_width_chars(30); label.set_max_width_chars(30); }
                if column == 2 {
                    if let Some(at) = config.as_ref().and_then(|c| c.schedule.next_after(now()).ok().flatten()) {
                        label.set_tooltip_text(Some(&display_time(at)));
                    }
                }
                self.columns[column].add_widget(&label);
                grid.attach(&label, column as i32, 0, 1, 1);
            }
            let status = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let (symbol, title, color) = match job.last_status.as_deref() {
                Some("completed") => ("object-select-symbolic", "Success", "success"),
                Some("failed") => ("dialog-error-symbolic", "Failed", "error"),
                Some("cancelled") => ("process-stop-symbolic", "Cancelled", "dim-label"),
                Some("running") => ("content-loading-symbolic", "Running", "accent"),
                _ => ("document-open-recent-symbolic", "Never ran", "dim-label"),
            };
            let icon = gtk::Image::from_icon_name(symbol);
            icon.add_css_class(color);
            icon.set_pixel_size(24);
            status.append(&icon);
            let labels = gtk::Box::new(gtk::Orientation::Vertical, 4);
            let title = gtk::Label::new(Some(title));
            title.set_xalign(0.0);
            labels.append(&title);
            if let Some(at) = job.last_run_at {
                let date = gtk::Label::new(Some(&short_time(at)));
                date.set_xalign(0.0);
                date.add_css_class("dim-label");
                date.set_tooltip_text(Some(&display_time(at)));
                labels.append(&date);
            }
            status.append(&labels);
            self.columns[3].add_widget(&status);
            grid.attach(&status, 3, 0, 1, 1);

            let toggle = job_toggle(job.enabled);
            toggle.set_tooltip_text(Some("Enable this schedule"));
            self.columns[4].add_widget(&toggle);
            grid.attach(&toggle, 4, 0, 1, 1);
            toggle.connect_active_notify({
                let view = self.clone();
                let id = job.id.clone();
                move |toggle| {
                    let enabled = toggle.is_active();
                    toggle.set_sensitive(false);
                    let view = view.clone();
                    let id = id.clone();
                    let database = view.database.clone();
                    glib::spawn_future_local(async move {
                        let result = relm4::spawn(async move {
                            database
                                .lock()
                                .await
                                .set_job_enabled(&id, enabled, now())
                                .await
                        })
                        .await;
                        view.finish(result);
                    });
                }
            });
            let menu = gtk::MenuButton::builder()
                .icon_name("view-more-symbolic")
                .tooltip_text("Schedule actions")
                .valign(gtk::Align::Center)
                .build();
            let popover = gtk::Popover::new();
            let action_row = adw::ActionRow::new();
            let actions = self.job_actions(&action_row, &job);
            actions.set_orientation(gtk::Orientation::Vertical);
            popover.set_child(Some(&action_row));
            menu.set_popover(Some(&popover));
            self.columns[5].add_widget(&menu);
            grid.attach(&menu, 5, 0, 1, 1);
            row.set_child(Some(&grid));
            retained.push(row.clone());
            if wanted.as_deref() == Some(&job.id) {
                selected = Some(row);
            }
        }
        merge_rows(&list, &retained);
        if selected.is_none() {
            selected = list.row_at_index(0);
        }
        if list.selected_row() != selected { list.select_row(selected.as_ref()); }
        else if wanted.as_ref().is_some_and(|id| !matches!((previous.iter().find(|job| &job.id == id), self.definitions.borrow().iter().find(|job| &job.id == id)), (Some(old), Some(new)) if same_job(old, new))) { self.render_details(); }
        if selected.is_none() {
            self.selected.borrow_mut().take();
            self.render_details();
        }
        if let (Some(scroll), Some(value)) = (scroll, scroll_value) {
            scroll.vadjustment().set_value(value);
        }
    }
    /// Shows actions and run/output details for the selected retained report, never a source path.
    fn render_details(&self) {
        let Some(details) = self.details.upgrade() else {
            return;
        };
        while let Some(child) = details.first_child() {
            details.remove(&child);
        }
        let selected = self.selected.borrow().clone();
        let job = self
            .definitions
            .borrow()
            .iter()
            .find(|job| Some(&job.id) == selected.as_ref())
            .cloned();
        details.set_visible(job.is_some());
        let Some(job) = job else {
            return;
        };
        let header = adw::ActionRow::new();
        header.set_use_markup(true);
        header.set_title(&format!("<span size=\"large\" weight=\"bold\">{}</span>", glib::markup_escape_text(&job.name)));
        let file_icon = gtk::Image::from_icon_name("text-x-generic-symbolic");
        file_icon.set_pixel_size(40);
        header.add_prefix(&file_icon);
        header.set_subtitle(if job.enabled { "Enabled" } else { "Disabled" });
        header.set_margin_start(16);
        header.set_margin_end(16);
        header.set_margin_top(12);
        header.set_margin_bottom(12);
        let actions = self.job_actions(&header, &job);
        let overflow_actions = gtk::Box::new(gtk::Orientation::Vertical, 6);
        // Keep Run Now directly accessible; edit/delete share a compact overflow.
        let mut buttons = Vec::new();
        let mut child = actions.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            buttons.push(widget);
        }
        for button in buttons.into_iter().skip(1) {
            actions.remove(&button);
            overflow_actions.append(&button);
        }
        let popover = gtk::Popover::new();
        popover.set_child(Some(&overflow_actions));
        let menu = gtk::MenuButton::builder().icon_name("view-more-symbolic").popover(&popover).valign(gtk::Align::Center).build();
        actions.append(&menu);
        if let Some(run) = actions.first_child().and_then(|widget| widget.downcast::<gtk::Button>().ok()) {
            let button_content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            button_content.append(&gtk::Image::from_icon_name("media-playback-start-symbolic"));
            button_content.append(&gtk::Label::new(Some("Run Now")));
            run.set_child(Some(&button_content));
        }
        details.append(&header);
        details.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let content = gtk::Grid::builder().column_homogeneous(false).column_spacing(32).margin_start(24).margin_end(24).margin_top(12).margin_bottom(24).build();
        let left = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let right = gtk::Box::new(gtk::Orientation::Vertical, 10);
        // Request only the content's natural width. Long report/path text can
        // move the right column, but unused space must not stretch the left.
        left.set_hexpand(false); right.set_hexpand(false);
        content.attach(&left, 0, 0, 1, 1);
        content.attach(&right, 1, 0, 1, 1);
        details.append(&content);
        detail_heading(&left, "Report");
        let report_title = job.report_title.as_deref().unwrap_or("Report title unavailable");
        let report_description = match job.source_filename.as_deref() {
            Some(filename) => format!("{report_title} [{filename}]"),
            None => report_title.to_owned(),
        };
        let report_name = table_label(&report_description);
        left.append(&report_name);
        left.append(&table_label(&format!("Captured: {}", job.imported_at.map(short_time).unwrap_or_else(|| "Unavailable".into()))));
        detail_heading(&left, "Job");
        detail_heading(&right, "Schedule");
        match serde_json::from_str::<crate::scheduler::configuration::JobConfiguration>(&job.configuration_json) {
            Ok(config) => {
                let description = detail_schedule(&config.schedule);
                let schedule = gtk::Label::new(Some(&description));
                schedule.set_wrap(true); schedule.set_max_width_chars(36); schedule.set_xalign(0.0); schedule.set_tooltip_text(Some(&description));
                right.append(&schedule);
                let prompts = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                prompts.append(&gtk::Label::new(Some(if config.prompts.is_empty() { "Prompt values: None" } else { "Prompt values: Set" })));
                let info = gtk::MenuButton::builder().icon_name("dialog-information-symbolic").tooltip_text("Prompt values").build();
                info.add_css_class("flat");
                info.add_css_class("scheduler-inline-button");
                info.set_valign(gtk::Align::Center);
                info.set_sensitive(!config.prompts.is_empty());
                let popover = gtk::Popover::new();
                let values = gtk::Grid::builder().column_spacing(16).row_spacing(8).margin_start(12).margin_end(12).margin_top(12).margin_bottom(12).build();
                values.set_focusable(true);
                for (index, (name, value)) in config.prompts.iter().enumerate() {
                    let value = match value { crate::scheduler::configuration::PromptRule::Fixed(value) => value.as_str(), crate::scheduler::configuration::PromptRule::Automatic => "Automatic" };
                    for (column, text, width) in [(0, name.as_str(), 20), (1, value, 30)] {
                        let label = table_label(text); label.set_width_chars(width); label.set_max_width_chars(width);
                        label.set_selectable(true);
                        values.attach(&label, column, index as i32, 1, 1);
                    }
                }
                popover.set_child(Some(&values));
                popover.connect_map(move |_| { values.grab_focus(); });
                info.set_popover(Some(&popover)); prompts.append(&info); left.append(&prompts);
                let output_type = if config.output.kind == "file" { "File" } else { &config.output.kind };
                left.append(&table_label(&format!("Output Type: {output_type}")));
                if let Ok(options) = config.output.file_options() {
                    let output = output_row(&options.folder, &options.filename, job.last_outputs_json.as_deref());
                    output.set_margin_start(0); output.set_margin_end(0); output.set_margin_bottom(0);
                    left.append(&output);
                }
                right.append(&table_label(&format!("Last Run: {}", job.last_run_at.map(short_time).unwrap_or_else(|| "Never ran".into()))));
                let next = config.schedule.next_after(now()).ok().flatten();
                right.append(&table_label(&format!("Next Run: {}", if job.enabled { next.map(short_time).unwrap_or_else(|| "None".into()) } else { "Disabled".into() })));
            }
            Err(error) => { let error = table_label(&format!("Run options need attention: {error}")); error.add_css_class("error"); left.append(&error); }
        }
        detail_heading(&right, "History");
        right.append(&table_label(&format!("Number of runs: {}", job.run_count)));
        let history = gtk::LinkButton::with_label("akhsia:run-history", "View run history");
        history.add_css_class("scheduler-inline-link");
        history.set_halign(gtk::Align::Start);
        right.append(&history);
        let mut child = right.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            if let Ok(label) = widget.downcast::<gtk::Label>() {
                label.set_hexpand(false);
                label.set_width_chars(-1);
                label.set_ellipsize(gtk::pango::EllipsizeMode::None);
            }
        }
        history.connect_activate_link({
            let view = self.clone();
            let scope = (job.id.clone(), job.name.clone());
            move |_| {
                if let Some(tabs) = view.tabs.upgrade() { tabs.set_visible_child_name("history"); }
                *view.history_scope.borrow_mut() = Some(scope.clone());
                view.update_search_chip();
                view.apply_history_search();
                glib::Propagation::Stop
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
    fn job_actions(
        &self,
        row: &adw::ActionRow,
        job: &crate::application_database::jobs::Model,
    ) -> gtk::Box {
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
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
                window.group().add_window(&dialog.window);
                dialog.alert.present();
            }
        });
        actions
    }

    /// Shows actual resolved prompts and results, with active-run cancellation and reveal actions.
    fn render_history(&self, records: Vec<crate::application_database::runs::RunRecord>) {
        let Some(history) = self.history.upgrade() else {
            return;
        };
        if !self.history_scroll_connected.replace(true) {
            history.set_vexpand(true);
            let scroll = history
                .ancestor(gtk::ScrolledWindow::static_type())
                .and_then(|w| w.downcast::<gtk::ScrolledWindow>().ok());
            if let Some(scroll) = scroll {
                let view = self.clone();
                scroll
                    .vadjustment()
                    .connect_value_changed(move |adjustment| {
                        if adjustment.value() + adjustment.page_size() >= adjustment.upper() - 160.0
                        {
                            view.load_more_history();
                        }
                    });
            }
        }
        let reached_end = records.len() < 200;
        let previous = self.history_records.borrow().clone();
        let mut merged = previous.clone();
        for record in records {
            if let Some(existing) = merged.iter_mut().find(|existing| existing.id == record.id) {
                *existing = record;
            } else {
                merged.push(record);
            }
        }
        merged.sort_by(|left, right| {
            right
                .started_at
                .or(right.finished_at)
                .unwrap_or(right.scheduled_at)
                .cmp(&left.started_at.or(left.finished_at).unwrap_or(left.scheduled_at))
                .then_with(|| right.id.cmp(&left.id))
        });
        if let Some(record) = merged.last() {
            let cursor = (
                record.started_at.or(record.finished_at).unwrap_or(record.scheduled_at),
                record.id.clone(),
            );
            *self.history_cursor.borrow_mut() = Some(cursor);
        }
        *self.history_records.borrow_mut() = merged.clone();
        self.history_end.set(self.history_end.get() || reached_end);
        let old_scroll = history
            .ancestor(gtk::ScrolledWindow::static_type())
            .and_then(|w| w.downcast::<gtk::ScrolledWindow>().ok())
            .map(|scroll| scroll.vadjustment().value());
        let mut retained = Vec::new();
        for record in &merged {
            if previous.iter().any(|old| old == record) {
                if let Some(row) = find_row(&history, &record.id) { retained.push(row); continue; }
            }
            retained.push(self.history_row(record));
        }
        if !self.history_end.get() {
            if let Some(row) = find_row(&history, "history-loading") { retained.push(row); }
            else { append_history_loading(&history); retained.push(find_row(&history, "history-loading").unwrap()); }
        }
        merge_rows(&history, &retained);
        if let Some((scroll, value)) = history
            .ancestor(gtk::ScrolledWindow::static_type())
            .and_then(|w| w.downcast::<gtk::ScrolledWindow>().ok())
            .zip(old_scroll)
        {
            scroll.vadjustment().set_value(value);
        }
    }

    /// Appends the next stable history page when scrolling approaches the end.
    fn load_more_history(&self) {
        if !self.history_valid.get() || self.history_end.get() || self.history_loading.replace(true) {
            return;
        }
        let Some((before, before_id)) = self.history_cursor.borrow().clone() else {
            self.history_loading.set(false);
            return;
        };
        let view = self.clone();
        let database = self.database.clone();
        let search = self.history_search.borrow().clone();
        let generation = self.history_generation.get();
        glib::spawn_future_local(async move {
            let result =
                relm4::spawn(
                    async move { database.lock().await.search_history(&search, Some((before, &before_id)), 200).await },
                )
                .await;
            if generation != view.history_generation.get() { return; }
            view.history_loading.set(false);
            if let Ok(Ok(records)) = result {
                if records.is_empty() {
                    view.history_end.set(true);
                    if let Some(history) = view.history.upgrade() {
                        remove_history_loading(&history);
                    }
                } else {
                    view.history_end.set(records.len() < 200);
                    if let Some(record) = records.last() {
                        *view.history_cursor.borrow_mut() = Some((
                            record.started_at.or(record.finished_at).unwrap_or(record.scheduled_at),
                            record.id.clone(),
                        ));
                    }
                    view.history_records.borrow_mut().extend(records.iter().cloned());
                    view.append_history(records);
                }
            }
        });
    }

    /// Appends older records without clearing rows already fetched for this history view.
    fn append_history(&self, records: Vec<crate::application_database::runs::RunRecord>) {
        // Reuse the renderer while retaining the scroll's near-bottom position.
        if let Some(list) = self.history.upgrade() {
            remove_history_loading(&list);
            let adjustment = list
                .ancestor(gtk::ScrolledWindow::static_type())
                .and_then(|w| w.downcast::<gtk::ScrolledWindow>().ok())
                .map(|s| s.vadjustment().value());
            for record in records {
                list.append(&self.history_row(&record));
            }
            if !self.history_end.get() {
                append_history_loading(&list);
            }
            if let Some(scroll) = list
                .ancestor(gtk::ScrolledWindow::static_type())
                .and_then(|w| w.downcast::<gtk::ScrolledWindow>().ok())
            {
                if let Some(value) = adjustment {
                    scroll.vadjustment().set_value(value);
                }
            }
        }
    }

    /// Builds one complete record row for both initial history pages and later appended pages.
    fn history_row(&self, record: &crate::application_database::runs::RunRecord) -> gtk::ListBoxRow {
        let row = gtk::ListBoxRow::new();
        row.set_widget_name(&record.id);
        let body = gtk::Grid::builder().column_spacing(12).build();
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        body.set_margin_start(14);
        body.set_margin_end(14);
        body.set_margin_top(12);
        body.set_margin_bottom(12);
        let name = history_cell(&record.job_name, 0);
        name.add_css_class("heading");
        name.set_hexpand(false);
        name.set_width_chars(12);
        name.set_max_width_chars(30);
        self.history_columns[0].add_widget(&name);
        body.attach(&name, 0, 0, 1, 1);
        let (symbol, color) = match record.status.as_str() {
            "completed" => ("object-select-symbolic", "success"),
            "failed" | "interrupted" => ("dialog-error-symbolic", "error"),
            "running" => ("content-loading-symbolic", "accent"),
            _ => ("process-stop-symbolic", "dim-label"),
        };
        let icon = gtk::Image::from_icon_name(symbol);
        icon.add_css_class(color);
        icon.set_tooltip_text(Some(&record.status));
        self.history_columns[1].add_widget(&icon);
        body.attach(&icon, 1, 0, 1, 1);
        let time = history_cell(&record.finished_at.map(relative_completion).unwrap_or_else(|| "Running…".into()), 2);
        time.set_width_chars(18);
        time.set_hexpand(false);
        time.set_tooltip_text(record.finished_at.map(display_time).as_deref());
        self.history_columns[2].add_widget(&time);
        body.attach(&time, 2, 0, 1, 1);
        // Runs made before the `\\?\` was dropped when a file is written still have it in what was stored.
        let outputs: Vec<std::path::PathBuf> = record
            .outputs_json
            .as_deref()
            .and_then(|json| serde_json::from_str::<Vec<std::path::PathBuf>>(json).ok())
            .unwrap_or_default()
            .iter()
            .map(|path| crate::platform::simplify_path(path))
            .collect();
        // Describe actual outputs rather than the configured template, which
        // may differ after interpolation or collision handling.
        let outcome = if record.status == "completed" && !outputs.is_empty() {
            format!("Wrote {}", outputs.iter().map(|path| path.to_string_lossy()).collect::<Vec<_>>().join(", "))
        } else {
            record.result.clone().unwrap_or_else(|| match record.status.as_str() {
                "running" => "Running…",
                "failed" => "Report failed.",
                "cancelled" => "Run cancelled.",
                "interrupted" => "Run interrupted.",
                "completed" => "Report completed.",
                _ => "Run skipped.",
            }.into())
        };
        let outcome_label = history_cell(&outcome, 3);
        outcome_label.set_single_line_mode(true);
        self.history_columns[3].add_widget(&outcome_label);
        body.attach(&outcome_label, 3, 0, 1, 1);
        let info = gtk::MenuButton::builder().icon_name("dialog-information-symbolic").tooltip_text("Run details").build();
        let popover = gtk::Popover::new();
        let fields = gtk::Box::new(gtk::Orientation::Vertical, 10);
        fields.set_margin_top(12);
        fields.set_margin_bottom(12);
        fields.set_margin_start(12);
        fields.set_margin_end(12);
        let duration = record.started_at.zip(record.finished_at).map(|(start, end)| format!("{} seconds", end.saturating_sub(start).max(0))).unwrap_or_else(|| "—".into());
        let output_type = record.configuration_json.as_deref().and_then(|json| serde_json::from_str::<crate::scheduler::configuration::JobConfiguration>(json).ok()).map(|config| if config.output.kind == "file" { "File".to_owned() } else { config.output.kind }).unwrap_or_else(|| "Unknown".into());
        for (title, value) in [
            ("Enqueued", iso_run_time(record.enqueued_at)),
            ("Started", iso_run_time(record.started_at)),
            ("Completed", iso_run_time(record.finished_at)),
            ("Duration", duration), ("Status", record.status.clone()), ("Output", output_type),
        ] {
            let label = gtk::Label::new(Some(&format!("{title}: {value}")));
            label.set_xalign(0.0);
            label.set_selectable(true);
            fields.append(&label);
        }
        if let Some(message) = &record.result {
            let label = gtk::Label::new(Some(message));
            label.set_wrap(true);
            label.set_max_width_chars(60);
            label.set_xalign(0.0);
            fields.append(&label);
        }
        for path in &outputs {
            let uri = gtk::gio::File::for_path(path).uri();
            let label = gtk::Label::new(None);
            label.set_markup(&format!("Output Path: <a href=\"{}\">{}</a>", glib::markup_escape_text(&uri), glib::markup_escape_text(&path.to_string_lossy())));
            label.set_wrap(true);
            label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            label.set_lines(2);
            label.set_max_width_chars(60);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_xalign(0.0);
            label.set_tooltip_text(Some(&path.to_string_lossy()));
            fields.append(&label);
        }
        // GTK selects a selectable label's contents when it receives initial
        // keyboard focus. Start on the container so copying remains opt-in.
        fields.set_focusable(true);
        popover.connect_map({
            let fields = fields.clone();
            move |_| {
                fields.grab_focus();
                let mut child = fields.first_child();
                while let Some(widget) = child {
                    child = widget.next_sibling();
                    if let Ok(label) = widget.downcast::<gtk::Label>() {
                        if label.is_selectable() {
                            label.select_region(0, 0);
                        }
                    }
                }
            }
        });
        popover.set_child(Some(&fields));
        info.set_popover(Some(&popover));
        actions.append(&info);
        if record.status == "running" {
            let cancel = gtk::Button::from_icon_name("process-stop-symbolic");
            cancel.set_tooltip_text(Some("Cancel run"));
            let control = self.control.clone();
            let id = record.id.clone();
            cancel.connect_clicked(move |button| { control.cancel(&id); button.set_sensitive(false); });
            actions.append(&cancel);
        }
        use glib::variant::ToVariant;
        let reveal = gtk::Button::from_icon_name("folder-open-symbolic");
        reveal.set_tooltip_text(Some("Show in folder"));
        reveal.set_sensitive(!outputs.is_empty());
        reveal.set_action_name(Some("app.reveal-scheduled-output"));
        reveal.set_action_target_value(Some(&record.id.to_variant()));
        actions.append(&reveal);
        self.history_columns[4].add_widget(&actions);
        body.attach(&actions, 4, 0, 1, 1);
        row.set_child(Some(&body));
        row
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
    row.append(&gtk::Label::new(Some("Output Path:")));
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
    reveal.add_css_class("scheduler-inline-button");
    reveal.set_valign(gtk::Align::Center);
    reveal.set_tooltip_text(Some(
        "Reveal the most recent export, or open the export folder",
    ));
    let folder = folder.to_path_buf();
    let outputs: Vec<std::path::PathBuf> = outputs
        .and_then(|json| serde_json::from_str::<Vec<std::path::PathBuf>>(json).ok())
        .unwrap_or_default()
        .iter()
        .map(|path| crate::platform::simplify_path(path))
        .collect();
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
    use adw::prelude::*;

    /// A job's switch keeps its natural size when its column is widened by the heading above it (issue #61).
    #[relm4::gtk::test]
    fn the_job_switch_is_not_stretched_by_a_wider_heading() {
        adw::init().unwrap();
        let columns = relm4::gtk::SizeGroup::new(relm4::gtk::SizeGroupMode::Horizontal);
        let grid = super::job_table_grid();
        let heading = relm4::gtk::Label::new(Some("A much wider heading than the switch"));
        columns.add_widget(&heading);
        grid.attach(&heading, 0, 0, 1, 1);
        let toggle = super::job_toggle(true);
        columns.add_widget(&toggle);
        grid.attach(&toggle, 0, 1, 1, 1);
        // A wide window leaves spare width, which an expanding neighbour takes and a fill-aligned switch would stretch into.
        let spare = relm4::gtk::Label::new(Some("spare"));
        spare.set_hexpand(true);
        grid.attach(&spare, 0, 2, 1, 1);
        let window = relm4::gtk::Window::builder().default_width(1000).build();
        window.set_child(Some(&grid));
        window.present();
        for _ in 0..50 {
            relm4::gtk::glib::MainContext::default().iteration(false);
        }
        let (natural, _, _, _) = toggle.measure(relm4::gtk::Orientation::Horizontal, -1);
        assert!(toggle.width() <= natural, "the switch is {} wide, more than its natural {natural}", toggle.width());
        window.destroy();
    }

    /// Automatic refresh must remove rows without removing the centered empty-state widget.
    #[relm4::gtk::test]
    fn empty_state_survives_repeated_refreshes() {
        adw::init().unwrap();
        let list = relm4::gtk::ListBox::new();
        let placeholder = super::empty_state("appointment-soon-symbolic", "No schedules");
        list.set_placeholder(Some(&placeholder));
        // GTK keeps the placeholder as a child rather than a list row. Clearing
        // arbitrary children would lose it when the list becomes empty again.
        for _ in 0..3 {
            list.append(&relm4::gtk::Label::new(Some("Temporary schedule")));
            super::clear(&list);
            assert!(list.row_at_index(0).is_none());
            assert!(
                placeholder.parent().is_some(),
                "Refresh must retain the empty-state widget"
            );
        }
    }

    /// Finishing pagination must remove its transient row when the final page has no records.
    #[relm4::gtk::test]
    fn history_loading_row_can_be_removed_after_empty_final_page() {
        adw::init().unwrap();
        let list = relm4::gtk::ListBox::new();
        super::append_history_loading(&list);
        assert_eq!(list.row_at_index(0).unwrap().widget_name(), "history-loading");

        // A short last page can be followed by an empty page when the prior page
        // contained exactly the page size. The spinner must not imply more data.
        super::remove_history_loading(&list);
        assert!(list.row_at_index(0).is_none());
    }

    /// Refreshes must preserve retained widgets and their selection when neighbors change.
    #[relm4::gtk::test]
    fn keyed_merge_preserves_existing_rows_and_selection() {
        adw::init().unwrap();
        let list = relm4::gtk::ListBox::new();
        let first = relm4::gtk::ListBoxRow::new();
        first.set_widget_name("first");
        let retained = relm4::gtk::ListBoxRow::new();
        retained.set_widget_name("retained");
        super::merge_rows(&list, &[first.clone(), retained.clone()]);
        list.select_row(Some(&retained));
        // The same row owns any focus/popover state. A refresh with identical
        // identities must never detach it just to re-render unchanged data.
        super::merge_rows(&list, &[first.clone(), retained.clone()]);
        assert_eq!(list.selected_row(), Some(retained.clone()));
        let inserted = relm4::gtk::ListBoxRow::new();
        super::merge_rows(&list, &[inserted.clone(), first.clone(), retained.clone()]);
        assert_eq!(list.row_at_index(2), Some(retained.clone()));
        assert_eq!(list.selected_row(), Some(retained.clone()));
        super::merge_rows(&list, &[inserted, retained.clone()]);
        assert_eq!(list.row_at_index(1), Some(retained.clone()));
        assert_eq!(list.selected_row(), Some(retained));
        assert!(first.parent().is_none());
    }

    /// Human descriptions must preserve the selected weekdays, time, and zone.
    #[test]
    fn detail_cron_description_identifies_days_and_local_time() {
        use crate::scheduler::recurrence::ScheduleRule;
        assert_eq!(super::detail_schedule(&ScheduleRule::CronLocal { expression: "0 9 * * 1,3,5".into() }), "Every Mon, Wed, Fri at 9AM local time");
        assert_eq!(super::detail_schedule(&ScheduleRule::CronUtc { expression: "30 17 * * *".into() }), "Every day at 5:30PM UTC");
    }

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
    let scroll = list
        .ancestor(gtk::ScrolledWindow::static_type())
        .and_then(|widget| widget.downcast::<gtk::ScrolledWindow>().ok());
    let position = scroll.as_ref().map(|scroll| scroll.vadjustment().value());
    while let Some(row) = list.row_at_index(0) {
        list.remove(&row);
    }
    if let (Some(scroll), Some(position)) = (scroll, position) {
        // Replacement rows get their size during layout. Restore afterwards,
        // clamped to the new range if rows were removed by a refresh.
        glib::timeout_add_local_once(std::time::Duration::from_millis(30), move || {
            let adjustment = scroll.vadjustment();
            adjustment.set_value(position.clamp(
                adjustment.lower(),
                (adjustment.upper() - adjustment.page_size()).max(adjustment.lower()),
            ));
        });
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

/// Creates a bounded label with a tooltip so long values cannot widen the table/window.
fn table_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_width_chars(1);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_tooltip_text(Some(text));
    label
}
/// Keeps headings and selected details fixed while only schedule rows scroll.
fn schedule_page(tabs: &adw::ViewStack, columns: &[gtk::SizeGroup]) -> (gtk::ListBox, gtk::Box, gtk::Box) {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 12);
    panel.set_margin_start(24);
    panel.set_margin_end(24);
    panel.set_margin_bottom(16);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_margin_top(12);
    panel.append(&actions);
    let headings = gtk::Grid::builder()
        .column_homogeneous(false)
        .column_spacing(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    for (index, title) in [
        "Report",
        "Schedule",
        "Next Run",
        "Last Run Status",
        "Enabled",
        "",
    ]
    .iter()
    .enumerate()
    {
        let label = table_label(title);
        if index == 0 { label.set_width_chars(30); label.set_max_width_chars(30); }
        if index >= 3 { label.set_hexpand(false); label.set_width_chars(-1); }
        label.add_css_class("heading");
        columns[index].add_widget(&label);
        headings.attach(&label, index as i32, 0, 1, 1);
    }
    panel.append(&headings);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.set_vexpand(true);
    list.set_placeholder(Some(&empty_state(
        "appointment-soon-symbolic",
        "No schedules",
    )));
    list.add_css_class("boxed-list");
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .min_content_height(120)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&list)
        .build();
    style_scrolling_card(&scroll, &list);
    panel.append(&scroll);
    let details = gtk::Box::new(gtk::Orientation::Vertical, 8);
    details.add_css_class("card");
    panel.append(&details);
    tabs.add_titled_with_icon(
        &panel,
        Some("schedules"),
        "Schedules",
        "appointment-soon-symbolic",
    );
    (list, actions, details)
}

/// Centers an icon and explanatory text within an otherwise empty scrolling card.
fn empty_state(icon: &str, text: &str) -> gtk::Box {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 16);
    content.set_valign(gtk::Align::Center);
    content.set_halign(gtk::Align::Center);
    content.set_vexpand(true);
    content.set_hexpand(true);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    let image = gtk::Image::from_icon_name(icon);
    image.set_pixel_size(64);
    image.add_css_class("dim-label");
    let label = gtk::Label::new(Some(text));
    label.add_css_class("title-3");
    label.set_wrap(true);
    label.set_natural_wrap_mode(gtk::NaturalWrapMode::None);
    label.set_xalign(0.0);
    content.append(&image);
    content.append(&label);
    content
}

/// Keeps the pagination indicator after all loaded history rows while another page is available.
fn append_history_loading(list: &gtk::ListBox) {
    let row = adw::ActionRow::builder()
        .title("Fetching more history…")
        .build();
    row.set_widget_name("history-loading");
    let spinner = gtk::Spinner::new();
    spinner.start();
    row.add_suffix(&spinner);
    list.append(&row);
}

/// Removes the old pagination row before older records are appended beneath it.
fn remove_history_loading(list: &gtk::ListBox) {
    let mut child = list.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        if widget.widget_name() == "history-loading" {
            list.remove(&widget);
        }
    }
}

/// Gives active work and upcoming calendar occurrences independent full-width scrolling cards.
fn jobs_page(tabs: &adw::ViewStack, active_columns: &[gtk::SizeGroup], upcoming_columns: &[gtk::SizeGroup]) -> (gtk::ListBox, gtk::ListBox) {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 12);
    panel.set_margin_start(24);
    panel.set_margin_end(24);
    panel.set_margin_top(20);
    panel.set_margin_bottom(24);
    let active = job_section(
        &panel,
        "Active Jobs",
        "No active jobs",
        "view-list-symbolic",
        &["Schedule Name", "Status", "Enqueued", "Started", "Actions"], active_columns,
    );
    let upcoming = job_section(
        &panel,
        "Upcoming Jobs",
        "No upcoming jobs in the next 24 hours",
        "appointment-soon-symbolic",
        &["Schedule Name", "Status", "Scheduled start", "Actions"], upcoming_columns,
    );
    tabs.add_titled_with_icon(&panel, Some("queue"), "Jobs", "view-list-symbolic");
    (active, upcoming)
}

/// Builds a bounded card whose empty state shares space with the adjacent section.
fn job_section(panel: &gtk::Box, title: &str, empty: &str, icon: &str, headings: &[&str], columns: &[gtk::SizeGroup]) -> gtk::ListBox {
    let heading = gtk::Label::new(Some(title));
    heading.set_xalign(0.0);
    heading.add_css_class("heading");
    panel.append(&heading);
    let header = job_table_grid();
    for (column, title) in headings.iter().enumerate() {
        let label = job_table_cell(title, column, headings.len()); label.add_css_class("heading");
        columns[column].add_widget(&label); header.attach(&label, column as i32, 0, 1, 1);
    }
    panel.append(&header);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    list.set_vexpand(true);
    let placeholder = empty_state(icon, empty);
    // Compact sections use a horizontal empty state to leave both cards visible.
    placeholder.set_orientation(gtk::Orientation::Horizontal);
    list.set_placeholder(Some(&placeholder));
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .min_content_height(100)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&list)
        .build();
    style_scrolling_card(&scroll, &list);
    panel.append(&scroll);
    list
}

/// Formats compact local timestamps while full timestamps remain available in tooltips.
fn short_time(at: i64) -> String {
    let Some(date) = glib::DateTime::from_unix_utc(at).ok().and_then(|date| date.to_local().ok()) else { return "Invalid time".into(); };
    let today = glib::DateTime::now_local().ok();
    let prefix = today.as_ref().and_then(|today| {
        let days = date.day_of_year() - today.day_of_year();
        if date.year() == today.year() && days == 0 { Some("Today".to_owned()) }
        else if date.year() == today.year() && days == 1 { Some("Tomorrow".to_owned()) }
        else { None }
    }).unwrap_or_else(|| date.format("%a, %b %-d").map(|text| text.to_string()).unwrap_or_default());
    format!("{} at {}", prefix, date.format("%-I:%M %p").map(|text| text.to_string()).unwrap_or_default())
}

/// Uses ISO local timestamps with an explicit offset for precise lifecycle details.
fn iso_run_time(at: Option<i64>) -> String {
    at.and_then(|at| glib::DateTime::from_unix_utc(at).ok()).and_then(|date| date.to_local().ok()).and_then(|date| date.format_iso8601().ok()).map(|text| text.to_string()).unwrap_or_else(|| "—".into())
}
/// Shows elapsed minutes for recent completions and short local dates for older runs.
fn relative_completion(at: i64) -> String {
    let elapsed = now().saturating_sub(at);
    if (0..60).contains(&elapsed) { "Just now".into() }
    else if (60..3600).contains(&elapsed) { let minutes = elapsed / 60; format!("{minutes} minute{} ago", if minutes == 1 { "" } else { "s" }) }
    else {
        let local = glib::DateTime::from_unix_utc(at).ok().and_then(|date| date.to_local().ok());
        let yesterday = glib::DateTime::now_local().ok().and_then(|date| date.add_days(-1).ok());
        if let (Some(date), Some(yesterday)) = (local, yesterday) {
            if date.year() == yesterday.year() && date.day_of_year() == yesterday.day_of_year() {
                return format!("Yesterday at {}", date.format("%-I:%M %p").unwrap_or_default());
            }
        }
        short_time(at)
    }
}

/// Finds a retained row by persistent identity without disturbing its popovers.
/// Whether two loads of a job look the same on screen. The scheduler's internal progress
/// marker (`checkpoint_at`) is not displayed and moves constantly, so it is ignored.
fn same_job(a: &crate::application_database::jobs::Model, b: &crate::application_database::jobs::Model) -> bool {
    let mut a = a.clone();
    a.checkpoint_at = b.checkpoint_at;
    a == *b
}

fn find_row(list: &gtk::ListBox, key: &str) -> Option<gtk::ListBoxRow> {
    let mut index = 0;
    while let Some(row) = list.row_at_index(index) {
        if row.widget_name() == key { return Some(row); }
        index += 1;
    }
    None
}
/// Inserts/removes only changed identities; unchanged widgets retain focus and open popovers.
fn merge_rows(list: &gtk::ListBox, wanted: &[gtk::ListBoxRow]) {
    let mut index = 0;
    while let Some(row) = list.row_at_index(index) {
        if !wanted.contains(&row) { list.remove(&row); } else { index += 1; }
    }
    for (index, row) in wanted.iter().enumerate() {
        if list.row_at_index(index as i32).as_ref() == Some(row) { continue; }
        if row.parent().is_some() { list.remove(row); }
        list.insert(row, index as i32);
    }
}

/// Keeps the rounded surface outside the scrolling content so its edges do not scroll or clip shadows.
fn style_scrolling_card(scroll: &gtk::ScrolledWindow, list: &gtk::ListBox) {
    list.remove_css_class("boxed-list");
    list.add_css_class("scheduler-list");
    scroll.add_css_class("card");
    scroll.add_css_class("scheduler-scrolling-card");
    scroll.set_overflow(gtk::Overflow::Hidden);
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        if let Some(display) = gtk::gdk::Display::default() {
            let css = gtk::CssProvider::new();
            css.load_from_data(".scheduler-inline-button, .scheduler-inline-button > button { min-height: 0; min-width: 0; padding: 0; } button.scheduler-inline-link { min-height: 0; min-width: 0; padding: 0; border-width: 0; } .scheduler-scrolling-card { border-radius: 12px; } .scheduler-list { background: transparent; } .scheduler-list > row { padding: 0; border-bottom: 1px solid alpha(@window_fg_color, 0.08); } .scheduler-list > row:last-child { border-bottom: none; }");
            gtk::style_context_add_provider_for_display(&display, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
    });
}

/// Adds a section heading with consistent separation from the previous section.
fn detail_heading(parent: &gtk::Box, text: &str) {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("heading"); label.set_xalign(0.0);
    if parent.first_child().is_some() { label.set_margin_top(12); }
    parent.append(&label);
}
/// Gives common day/time cron schedules a concise local or fixed-zone description.
pub(crate) fn detail_schedule(rule: &crate::scheduler::recurrence::ScheduleRule) -> String {
    use crate::scheduler::recurrence::ScheduleRule;
    let (expression, zone) = match rule {
        ScheduleRule::CronLocal { expression } => (expression, "local time".to_owned()),
        ScheduleRule::CronTimezone { expression, timezone } => (expression, timezone.clone()),
        ScheduleRule::CronUtc { expression } => (expression, "UTC".into()),
        _ => return rule.description().unwrap_or_else(|error| error),
    };
    let fields = expression.split_whitespace().collect::<Vec<_>>();
    if fields.len() == 5 && fields[2] == "*" && fields[3] == "*" {
        if let (Ok(minute), Ok(hour)) = (fields[0].parse::<u32>(), fields[1].parse::<u32>()) {
            let names = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
            let days = if fields[4] == "*" { Some("day".to_owned()) } else {
                fields[4].split(',').map(|day| day.parse::<usize>().ok().and_then(|day| names.get(day % 7)).map(|day| day.to_string()).or_else(|| names.iter().find(|name| name.eq_ignore_ascii_case(day)).map(|name| name.to_string()))).collect::<Option<Vec<_>>>().map(|days| days.join(", "))
            };
            if let Some(days) = days {
                let clock = if minute == 0 { format!("{}{}", (hour + 11) % 12 + 1, if hour < 12 { "AM" } else { "PM" }) } else { format!("{}:{minute:02}{}", (hour + 11) % 12 + 1, if hour < 12 { "AM" } else { "PM" }) };
                return format!("Every {days} at {clock} {zone}");
            }
        }
    }
    rule.description().unwrap_or_else(|error| error)
}

/// The switch that enables a job. It is centred in its column: the column is as wide as its heading, and a switch that
/// filled that width would be stretched into an oblong knob (issue #61).
fn job_toggle(enabled: bool) -> gtk::Switch {
    gtk::Switch::builder().active(enabled).halign(gtk::Align::Center).valign(gtk::Align::Center).build()
}

/// Shares the same geometry between fixed job headers and scrolling rows.
fn job_table_grid() -> gtk::Grid {
    gtk::Grid::builder().column_spacing(12).margin_start(12).margin_end(12).margin_top(10).margin_bottom(10).build()
}
/// Gives names priority while allowing timestamp cells to absorb available width.
fn job_table_cell(text: &str, column: usize, count: usize) -> gtk::Label {
    let label = table_label(text);
    if column == 0 {
        label.set_hexpand(false);
        label.set_width_chars(20);
        label.set_max_width_chars(30);
    }
    if column == 1 || column == count - 1 { label.set_hexpand(false); label.set_width_chars(-1); }
    label
}
/// Renders a row with natural-width status/actions and tooltip-backed local timestamps.
fn job_table_row(name: &str, status: &str, timestamps: &[Option<i64>], action: &gtk::Button, columns: &[gtk::SizeGroup]) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new(); let grid = job_table_grid();
    for (column, text) in [name, status].iter().enumerate() {
        let label = job_table_cell(text, column, columns.len()); columns[column].add_widget(&label); grid.attach(&label, column as i32, 0, 1, 1);
    }
    for (index, timestamp) in timestamps.iter().enumerate() {
        let label = job_table_cell(&timestamp.map(short_time).unwrap_or_else(|| "—".into()), index + 2, columns.len());
        label.set_tooltip_text(timestamp.map(display_time).as_deref()); columns[index + 2].add_widget(&label); grid.attach(&label, index as i32 + 2, 0, 1, 1);
    }
    action.set_valign(gtk::Align::Center); columns.last().unwrap().add_widget(action); grid.attach(action, columns.len() as i32 - 1, 0, 1, 1);
    row.set_child(Some(&grid)); row
}

/// Applies identical sizing policy to history headings and their corresponding row cells.
fn history_cell(text: &str, column: usize) -> gtk::Label {
    let label = table_label(text);
    label.set_hexpand(column == 3);
    match column {
        0 => { label.set_width_chars(12); label.set_max_width_chars(30); }
        2 => label.set_width_chars(18),
        3 => label.set_width_chars(1),
        _ => label.set_width_chars(-1),
    }
    label
}
