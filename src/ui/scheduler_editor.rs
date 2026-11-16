//! Schedule creation/reconfiguration with a frozen report and per-occurrence prompt rules.

use crate::application_database::jobs::Model;
use crate::application_services::SharedDatabase;
use crate::scheduler::{configuration::*, recurrence::ScheduleRule};
mod controls;
mod file_panel;
use crate::state::{PromptDataType, ReportDefinition};
use adw::prelude::*;
use controls::{Choice, append_row, entry_row, page};
use file_panel::FilePanel;
use relm4::gtk::{self, glib};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    path::PathBuf,
    rc::Rc,
};

/// Editor state stays on GTK; only validated plain data crosses to database workers.
struct Editor {
    window: glib::WeakRef<gtk::Window>,
    database: SharedDatabase,
    existing: Option<Model>,
    name: adw::EntryRow,
    source: gtk::Entry,
    frequency: Choice,
    pattern: adw::EntryRow,
    interval: adw::SpinRow,
    hour: adw::SpinRow,
    minute: adw::SpinRow,
    weekday: Choice,
    monthday: adw::SpinRow,
    once: adw::EntryRow,
    schedule_help: gtk::Label,
    missed: Choice,
    selection: Choice,
    missed_summary: adw::ActionRow,
    missed_window: gtk::Window,
    run_window: gtk::Window,
    run_message: gtk::Label,
    report_summary: adw::ActionRow,
    tabs: adw::ViewStack,
    output_type: Choice,
    output_host: gtk::Box,
    output_panel: RefCell<Option<Rc<FilePanel>>>,
    prompts: gtk::Box,
    values: RefCell<Vec<(String, gtk::CheckButton, adw::EntryRow)>>,
    report: RefCell<Option<ReportDefinition>>,
    replaced: Cell<bool>,
    saving: Cell<bool>,
    loading: Cell<bool>,
    load_generation: Cell<u64>,
    message: gtk::Label,
    saved: Rc<dyn Fn()>,
}

/// Opens a modal entry workflow; replacing a report rebuilds its run-option fields.
pub(crate) fn show(
    parent: &gtk::ApplicationWindow,
    database: SharedDatabase,
    existing: Option<(Model, PathBuf)>,
    saved: impl Fn() + 'static,
) {
    let window = gtk::Window::builder()
        .application(&relm4::main_application())
        .transient_for(parent)
        .modal(true)
        .title(if existing.is_some() {
            "Edit Schedule"
        } else {
            "New Schedule"
        })
        .default_width(760)
        .default_height(620)
        .build();
    let header = adw::HeaderBar::new();
    let cancel = gtk::Button::with_label("Cancel");
    let save = gtk::Button::with_label("Save Schedule");
    save.add_css_class("suggested-action");
    header.pack_start(&cancel);
    header.pack_end(&save);
    window.set_titlebar(Some(&header));
    let content = adw::ToolbarView::new();
    let tabs = adw::ViewStack::new();
    let switcher = adw::ViewSwitcher::builder()
        .stack(&tabs)
        .policy(adw::ViewSwitcherPolicy::Wide)
        .halign(gtk::Align::Center)
        .build();
    content.add_top_bar(&switcher);
    let report_body = page(&tabs, "report", "Report", "text-x-generic-symbolic");
    let name = entry_row(
        &report_body,
        "Schedule Name",
        "A name for this scheduled report",
    );
    let source = gtk::Entry::new();
    let report_summary = adw::ActionRow::builder()
        .title("Report snapshot")
        .subtitle("Choose a report. A frozen copy will be retained.")
        .build();
    report_summary.set_use_markup(false);
    let browse = gtk::Button::with_label("Choose Report…");
    browse.set_valign(gtk::Align::Center);
    report_summary.add_suffix(&browse);
    append_row(&report_body, &report_summary);
    let run_options = gtk::Button::with_label("Set Run Options…");
    report_body.append(&run_options);
    let (run_window, run_body) = options_window(&window, "Run Options");
    let prompts = gtk::Box::new(gtk::Orientation::Vertical, 12);
    run_body.append(&prompts);
    let run_message = gtk::Label::new(None);
    run_message.set_wrap(true);
    run_message.add_css_class("error");
    run_body.append(&run_message);
    let schedule_body = page(&tabs, "schedule", "Schedule", "appointment-soon-symbolic");
    let frequency = Choice::new(
        &schedule_body,
        "Frequency",
        &[
            ("daily", "Daily"),
            ("weekly", "Weekly"),
            ("monthly", "Monthly"),
            ("hourly", "Hourly"),
            ("interval", "Every N minutes"),
            ("once", "Once"),
            ("cron", "Custom cron (UTC)"),
        ],
    );
    let interval = spin_row(&schedule_body, "Every (minutes)", 1.0, 525600.0, 15.0);
    let weekday = Choice::new(
        &schedule_body,
        "Day of week",
        &[
            ("MON", "Monday"),
            ("TUE", "Tuesday"),
            ("WED", "Wednesday"),
            ("THU", "Thursday"),
            ("FRI", "Friday"),
            ("SAT", "Saturday"),
            ("SUN", "Sunday"),
        ],
    );
    let monthday = spin_row(&schedule_body, "Day of month", 1.0, 31.0, 1.0);
    let hour = spin_row(&schedule_body, "Hour (UTC)", 0.0, 23.0, 9.0);
    let minute = spin_row(&schedule_body, "Minute", 0.0, 59.0, 0.0);
    let once = entry_row(
        &schedule_body,
        "Date and time (UTC)",
        "2026-12-01T09:00:00Z",
    );
    let pattern = entry_row(
        &schedule_body,
        "Cron expression (UTC)",
        "Five fields: minute hour day month weekday",
    );
    pattern.set_text("0 9 * * *");
    let schedule_help = gtk::Label::new(None);
    schedule_help.set_wrap(true);
    schedule_help.set_xalign(0.0);
    schedule_help.set_selectable(true);
    schedule_body.append(&schedule_help);
    let missed_summary = adw::ActionRow::builder().title("Missed Runs").build();
    let gear = gtk::Button::from_icon_name("emblem-system-symbolic");
    gear.set_tooltip_text(Some("Configure missed runs"));
    gear.set_valign(gtk::Align::Center);
    missed_summary.add_suffix(&gear);
    append_row(&schedule_body, &missed_summary);
    let (missed_window, missed_body) = options_window(&window, "Missed Runs");
    let missed = Choice::new(
        &missed_body,
        "When runs were missed",
        &[
            ("skip", "Skip missed occurrences"),
            ("latest", "Run the latest missed occurrence"),
            ("all", "Run missed occurrences (maximum 50)"),
        ],
    );
    let selection = Choice::new(
        &missed_body,
        "If more than 50 were missed",
        &[
            ("choose", "Choose which occurrences to keep"),
            ("newest", "Keep the 50 most recent"),
            ("oldest", "Keep the 50 oldest"),
        ],
    );
    let missed_message = gtk::Label::new(None);
    missed_message.set_wrap(true);
    missed_message.add_css_class("error");
    missed_body.append(&missed_message);
    let output_body = page(&tabs, "output", "Output", "folder-symbolic");
    let output_type = Choice::new(&output_body, "Output Type", &[("file", "File")]);
    let output_host = gtk::Box::new(gtk::Orientation::Vertical, 12);
    output_body.append(&output_host);
    let message = gtk::Label::new(None);
    message.set_wrap(true);
    message.set_selectable(true);
    message.set_margin_start(24);
    message.set_margin_end(24);
    message.set_margin_bottom(12);
    content.add_bottom_bar(&message);
    content.set_content(Some(&tabs));
    window.set_child(Some(&content));
    let editor = Rc::new(Editor {
        window: window.downgrade(),
        database,
        existing: existing.as_ref().map(|(job, _)| job.clone()),
        name,
        source,
        frequency,
        pattern,
        interval,
        hour,
        minute,
        weekday,
        monthday,
        once,
        schedule_help,
        missed,
        selection,
        missed_summary,
        missed_window,
        run_window,
        run_message,
        report_summary,
        tabs,
        output_type,
        output_host,
        output_panel: RefCell::new(None),
        prompts,
        values: RefCell::new(Vec::new()),
        report: RefCell::new(None),
        replaced: Cell::new(false),
        saving: Cell::new(false),
        loading: Cell::new(false),
        load_generation: Cell::new(0),
        message,
        saved: Rc::new(saved),
    });
    // The retained report is a snapshot. Showing its internal/original path
    // would incorrectly suggest that the schedule reads a live report file.
    editor.source.set_visible(false);
    cancel.connect_clicked({
        let window = window.downgrade();
        move |_| {
            if let Some(window) = window.upgrade() {
                window.close();
            }
        }
    });
    save.connect_clicked({
        let editor = editor.clone();
        move |_| editor.save()
    });
    browse.connect_clicked({
        let editor = editor.clone();
        move |_| editor.choose_report()
    });
    gear.connect_clicked({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if let Some(editor) = editor.upgrade() {
                editor.missed_window.present();
            }
        }
    });
    run_options.connect_clicked({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if let Some(editor) = editor.upgrade() {
                editor.run_window.present();
            }
        }
    });
    editor.run_window.connect_close_request({
        let editor = Rc::downgrade(&editor);
        move |window| {
            if window.widget_name() != "validate-schedule-options" {
                return glib::Propagation::Proceed;
            }
            window.set_widget_name("schedule-options");
            let Some(editor) = editor.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let result = editor.report.borrow().as_ref().map(|report| {
                crate::ui::blueprint::prompt_dialog::scheduled_values::resolve(
                    &report.prompts,
                    &editor.prompt_rules(),
                    crate::scheduler::manager::now(),
                )
            });
            if let Some(Err(error)) = result {
                editor.run_message.set_text(&error);
                glib::Propagation::Stop
            } else {
                editor.run_message.set_text("");
                glib::Propagation::Proceed
            }
        }
    });
    editor.missed_window.connect_close_request({
        let editor = Rc::downgrade(&editor);
        move |window| {
            if window.widget_name() != "validate-schedule-options" {
                return glib::Propagation::Proceed;
            }
            window.set_widget_name("schedule-options");
            if let Some(editor) = editor.upgrade() {
                if editor.missed.active_id().as_deref() == Some("all")
                    && editor.selection.active_id().as_deref() == Some("choose")
                {
                    missed_message.set_text(
                        "Choose which occurrences to retain when more than 50 were missed.",
                    );
                    return glib::Propagation::Stop;
                }
            }
            missed_message.set_text("");
            glib::Propagation::Proceed
        }
    });
    editor.output_type.connect_changed({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if let Some(editor) = editor.upgrade() {
                editor.load_output(None);
            }
        }
    });
    for widget in [&editor.frequency, &editor.missed] {
        widget.connect_changed({
            let editor = Rc::downgrade(&editor);
            move |_| {
                if let Some(editor) = editor.upgrade() {
                    editor.preview();
                }
            }
        });
    }
    editor.pattern.connect_changed({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if let Some(editor) = editor.upgrade() {
                editor.preview();
            }
        }
    });
    for widget in [
        &editor.interval,
        &editor.hour,
        &editor.minute,
        &editor.monthday,
    ] {
        widget.connect_value_notify({
            let editor = Rc::downgrade(&editor);
            move |_| {
                if let Some(editor) = editor.upgrade() {
                    editor.preview();
                }
            }
        });
    }
    editor.weekday.connect_changed({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if let Some(editor) = editor.upgrade() {
                editor.preview();
            }
        }
    });
    editor.once.connect_changed({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if let Some(editor) = editor.upgrade() {
                editor.preview();
            }
        }
    });
    editor.selection.connect_changed({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if let Some(editor) = editor.upgrade() {
                editor.preview();
            }
        }
    });
    window.connect_close_request({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if editor.upgrade().is_some_and(|editor| editor.saving.get()) {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        }
    });
    window.connect_destroy({
        let missed = editor.missed_window.clone();
        let run = editor.run_window.clone();
        move |_| {
            missed.destroy();
            run.destroy();
        }
    });
    editor.load_output(None);
    if let Some((job, path)) = existing {
        editor.name.set_text(&job.name);
        match serde_json::from_str::<JobConfiguration>(&job.configuration_json) {
            Ok(configuration) => editor.apply(&configuration),
            Err(error) => {
                editor.message.set_text(&format!("These saved schedule settings cannot be loaded: {error}. The saved values have not been changed."));
                save.set_sensitive(false);
            }
        }
        editor.load_report(path, false);
    }
    editor.preview();

    window.present();
}

impl Editor {
    /// Collects concrete/automatic rules identically for focused validation and final save.
    fn prompt_rules(&self) -> BTreeMap<String, PromptRule> {
        self.values
            .borrow()
            .iter()
            .map(|(name, automatic, entry)| {
                (
                    name.clone(),
                    if automatic.is_active() {
                        PromptRule::Automatic
                    } else {
                        PromptRule::Fixed(entry.text().to_string())
                    },
                )
            })
            .collect()
    }
    /// Opens a native file picker and rebuilds prompt/query/page-set options for the chosen report.
    fn choose_report(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let editor = self.clone();
        glib::spawn_future_local(async move {
            if let Ok(file) = gtk::FileDialog::builder()
                .title("Choose Report")
                .build()
                .open_future(Some(&window))
                .await
            {
                if let Some(path) = file.path() {
                    editor.load_report(path, true);
                }
            }
        });
    }
    /// Parses on a worker; an invalid file never replaces the current valid draft.
    fn load_report(self: &Rc<Self>, path: PathBuf, replacing: bool) {
        self.loading.set(true);
        let generation = self.load_generation.get().wrapping_add(1);
        self.load_generation.set(generation);
        let editor = self.clone();
        glib::spawn_future_local(async move {
            let worker_path = path.clone();
            let loaded =
                relm4::spawn(async move { crate::report_storage::import_report(&worker_path) })
                    .await;
            if editor.load_generation.get() != generation {
                return;
            }
            editor.loading.set(false);
            match loaded {
                Ok(Ok(report)) => {
                    if let Some(panel) = editor.output_panel.borrow().as_ref() {
                        panel.set_report(&report);
                    }
                    editor
                        .report_summary
                        .set_subtitle(&format!("{} — a frozen copy will be used", report.title));
                    editor.source.set_text(&path.to_string_lossy());
                    editor.replaced.set(replacing);
                    if editor.name.text().is_empty() {
                        editor.name.set_text(&report.title);
                    }
                    while let Some(child) = editor.prompts.first_child() {
                        editor.prompts.remove(&child);
                    }
                    editor.values.borrow_mut().clear();
                    let old = if replacing {
                        None
                    } else {
                        editor.existing.as_ref().and_then(|job| {
                            serde_json::from_str::<JobConfiguration>(&job.configuration_json).ok()
                        })
                    };
                    for prompt in &report.prompts {
                        let label = gtk::Label::new(Some(&format!(
                            "{} ({})",
                            prompt.prompt_message, prompt.variable_name
                        )));
                        label.set_xalign(0.0);
                        label.set_wrap(true);
                        label.set_visible(false);
                        let entry = adw::EntryRow::builder()
                            .title(&prompt.prompt_message)
                            .build();
                        let auto = gtk::CheckButton::with_label(
                            "Automatic — resolve the date/time for each occurrence",
                        );
                        auto.set_visible(matches!(
                            prompt.data_type,
                            PromptDataType::Date(_)
                                | PromptDataType::Time(_)
                                | PromptDataType::DateTime(_)
                        ));
                        if let Some(rule) = old.as_ref().and_then(|configuration| {
                            configuration.prompts.get(&prompt.variable_name)
                        }) {
                            match rule {
                                PromptRule::Fixed(value) => entry.set_text(value),
                                PromptRule::Automatic => auto.set_active(true),
                            }
                        } else {
                            entry.set_text(&default_value(prompt));
                        }
                        entry.set_sensitive(!auto.is_active());
                        auto.connect_toggled({
                            let entry = entry.downgrade();
                            move |button| {
                                if let Some(entry) = entry.upgrade() {
                                    entry.set_sensitive(!button.is_active());
                                }
                            }
                        });
                        append_row(&editor.prompts, &entry);
                        editor.prompts.append(&auto);
                        editor.values.borrow_mut().push((
                            prompt.variable_name.clone(),
                            auto,
                            entry,
                        ));
                    }
                    if report.prompts.is_empty() {
                        editor
                            .prompts
                            .append(&gtk::Label::new(Some("This report has no prompts.")));
                    }
                    *editor.report.borrow_mut() = Some(report);
                    if let Some(configuration) = old {
                        if let Some(panel) = editor.output_panel.borrow().as_ref() {
                            if let Err(error) = panel.restore(&configuration.output) {
                                editor.message.set_text(&error);
                            }
                        }
                    }
                }
                Ok(Err(error)) => editor.message.set_text(&error),
                Err(error) => editor.message.set_text(&error.to_string()),
            }
        });
    }
    /// Converts friendly controls to explicit UTC rules; the next-runs preview uses local display.
    fn rule(&self) -> Result<ScheduleRule, String> {
        let text = self.pattern.text();
        let text = text.trim();
        let cron = match self.frequency.active_id().as_deref().unwrap_or("cron") {
            "interval" => {
                let minutes = self.interval.value() as i64;
                let seconds = minutes.checked_mul(60).ok_or("Interval is too large")?;
                let previous = self.existing.as_ref().and_then(|job| {
                    serde_json::from_str::<JobConfiguration>(&job.configuration_json).ok()
                });
                // Changing prompt/export options must not shift an unchanged interval's cadence.
                let anchor = match previous.map(|configuration| configuration.schedule) {
                    Some(ScheduleRule::Interval {
                        seconds: previous,
                        anchor,
                    }) if previous == seconds => anchor,
                    _ => crate::scheduler::manager::now(),
                };
                return Ok(ScheduleRule::Interval { seconds, anchor });
            }
            "once" => {
                return Ok(ScheduleRule::Once {
                    at: glib::DateTime::from_iso8601(
                        self.once.text().trim(),
                        Some(&glib::TimeZone::utc()),
                    )
                    .map_err(|_| "Enter a date/time such as 2026-12-01T09:00:00Z")?
                    .to_unix(),
                });
            }
            "hourly" => format!("{} * * * *", self.minute.value() as u32),
            "daily" => format!(
                "{} {} * * *",
                self.minute.value() as u32,
                self.hour.value() as u32
            ),
            "weekly" => format!(
                "{} {} * * {}",
                self.minute.value() as u32,
                self.hour.value() as u32,
                self.weekday.active_id().unwrap_or_else(|| "MON".into())
            ),
            "monthly" => format!(
                "{} {} {} * *",
                self.minute.value() as u32,
                self.hour.value() as u32,
                self.monthday.value() as u32
            ),
            _ => text.to_owned(),
        };
        let rule = ScheduleRule::CronUtc { expression: cron };
        rule.validate()?;
        Ok(rule)
    }
    /// Shows both the recurrence meaning and upcoming occurrences in the current timezone.
    fn preview(&self) {
        let frequency = self.frequency.active_id().unwrap_or_default();
        set_row_visible(&self.pattern, frequency == "cron");
        set_row_visible(&self.once, frequency == "once");
        set_row_visible(&self.interval, frequency == "interval");
        set_row_visible(
            &self.hour,
            matches!(frequency.as_str(), "daily" | "weekly" | "monthly"),
        );
        set_row_visible(
            &self.minute,
            matches!(
                frequency.as_str(),
                "hourly" | "daily" | "weekly" | "monthly"
            ),
        );
        self.weekday.set_visible(frequency == "weekly");
        set_row_visible(&self.monthday, frequency == "monthly");
        self.selection
            .set_visible(self.missed.active_id().as_deref() == Some("all"));
        self.missed_summary
            .set_subtitle(match self.missed.active_id().as_deref() {
                Some("latest") => "Run the latest missed occurrence",
                Some("all") => match self.selection.active_id().as_deref() {
                    Some("oldest") => "Run up to 50 missed occurrences, oldest first",
                    Some("newest") => "Run up to 50 most recent missed occurrences",
                    _ => "Run missed occurrences — choose which 50 to keep",
                },
                _ => "Skip missed occurrences",
            });
        let result = (|| {
            let rule = self.rule()?;
            let mut text = rule.description()?;
            let mut at = crate::scheduler::manager::now();
            for _ in 0..3 {
                if let Some(next) = rule.next_after(at)? {
                    at = next;
                    text.push_str(&format!(
                        "\n{}",
                        glib::DateTime::from_unix_utc(next)
                            .map_err(|e| e.to_string())?
                            .to_local()
                            .map_err(|e| e.to_string())?
                            .format("%Y-%m-%d %H:%M %Z")
                            .map_err(|e| e.to_string())?
                    ));
                }
            }
            Ok::<_, String>(text)
        })();
        self.schedule_help.set_text(&result.unwrap_or_else(|error| format!("{error}\nExamples: interval 15; daily 09:00; weekly MON 09:00; monthly 1 09:00; cron 0 9 * * *")));
    }
    /// Restores typed options when editing, leaving their identities unchanged until save.
    fn apply(&self, configuration: &JobConfiguration) {
        match &configuration.schedule {
            ScheduleRule::CronUtc { expression } => {
                self.frequency.set_active_id(Some("cron"));
                self.pattern.set_text(expression);
                // Friendly schedules serialize as the same UTC cron rules.
                // Recognize only exact simple shapes; custom expressions retain
                // their literal text and never get simplified or rewritten.
                if let Some((kind, hour, minute, day)) = friendly_cron(expression) {
                    self.hour.set_value(hour as f64);
                    self.minute.set_value(minute as f64);
                    if kind == "weekly" {
                        self.weekday.set_active_id(Some(&day));
                    }
                    if kind == "monthly" {
                        self.monthday.set_value(day.parse::<f64>().unwrap_or(1.0));
                    }
                    self.frequency.set_active_id(Some(kind));
                }
            }
            ScheduleRule::Interval { seconds, .. } => {
                self.frequency.set_active_id(Some("interval"));
                self.interval.set_value((seconds / 60) as f64);
            }
            ScheduleRule::Once { at } => {
                self.frequency.set_active_id(Some("once"));
                if let Ok(date) = glib::DateTime::from_unix_utc(*at) {
                    self.once
                        .set_text(&date.format("%Y-%m-%dT%H:%M:%SZ").unwrap_or_default());
                }
            }
        }
        self.missed.set_active_id(Some(match configuration.missed {
            MissedRunPolicy::Skip => "skip",
            MissedRunPolicy::Latest => "latest",
            MissedRunPolicy::All => "all",
        }));
        self.selection
            .set_active_id(Some(match configuration.catch_up_selection {
                Some(CatchUpSelection::Newest) => "newest",
                Some(CatchUpSelection::Oldest) => "oldest",
                None => "choose",
            }));
        self.load_output(Some(&configuration.output));
    }
    /// Installs the selected output implementation's settings panel dynamically.
    fn load_output(&self, definition: Option<&crate::scheduler::outputs::OutputDefinition>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        while let Some(child) = self.output_host.first_child() {
            self.output_host.remove(&child);
        }
        self.output_panel.borrow_mut().take();
        match FilePanel::new(definition, &window) {
            Ok(panel) => {
                if let Some(report) = self.report.borrow().as_ref() {
                    panel.set_report(report);
                    if let Some(definition) = definition {
                        let _ = panel.restore(definition);
                    }
                }
                self.output_host.append(&panel.view);
                *self.output_panel.borrow_mut() = Some(panel);
            }
            Err(error) => {
                self.output_host.append(&gtk::Label::new(Some(&error)));
                self.message.set_text(&error);
            }
        }
    }
    /// Validates the workflow before publishing a new snapshot or mutating a job revision.
    fn save(self: &Rc<Self>) {
        if self.loading.get() {
            self.message
                .set_text("Wait for the selected report to finish loading.");
            return;
        }
        if self.saving.get() {
            return;
        }
        let phase = Cell::new("report");
        for index in 0..self.tabs.pages().n_items() {
            if let Some(page) = self
                .tabs
                .pages()
                .item(index)
                .and_then(|item| item.downcast::<adw::ViewStackPage>().ok())
            {
                page.set_needs_attention(false);
            }
        }
        let draft = (|| {
            let report = self.report.borrow();
            let report = report.as_ref().ok_or("Choose a valid report first.")?;
            let prompts: BTreeMap<_, _> = self
                .values
                .borrow()
                .iter()
                .map(|(name, auto, entry)| {
                    (
                        name.clone(),
                        if auto.is_active() {
                            PromptRule::Automatic
                        } else {
                            PromptRule::Fixed(entry.text().to_string())
                        },
                    )
                })
                .collect();
            crate::ui::blueprint::prompt_dialog::scheduled_values::resolve(
                &report.prompts,
                &prompts,
                crate::scheduler::manager::now(),
            )?;
            phase.set("schedule");
            let rule = self.rule()?;
            if self.missed.active_id().as_deref() == Some("all")
                && self.selection.active_id().as_deref() == Some("choose")
            {
                return Err("Choose which 50 missed occurrences to retain in Missed Runs.".into());
            }
            phase.set("output");
            let output = self
                .output_panel
                .borrow()
                .as_ref()
                .ok_or("The selected output type or version is unavailable")?
                .values(report)?;
            let configuration = JobConfiguration {
                version: 1,
                schedule: rule,
                missed: match self.missed.active_id().as_deref() {
                    Some("all") => MissedRunPolicy::All,
                    Some("latest") => MissedRunPolicy::Latest,
                    _ => MissedRunPolicy::Skip,
                },
                catch_up_selection: match self.selection.active_id().as_deref() {
                    Some("newest") => Some(CatchUpSelection::Newest),
                    Some("oldest") => Some(CatchUpSelection::Oldest),
                    _ => None,
                },
                prompts,
                output,
            };
            configuration.validate()?;
            phase.set("report");
            if self.name.text().trim().is_empty() {
                return Err("Enter a schedule name.".into());
            }
            Ok::<_, String>(configuration)
        })();
        let configuration = match draft {
            Ok(configuration) => configuration,
            Err(error) => {
                self.message.set_text(&error);
                self.tabs.set_visible_child_name(phase.get());
                if error.starts_with("Prompt ") {
                    self.run_message.set_text(&error);
                    self.run_window.present();
                }
                if let Some(page) = self
                    .tabs
                    .pages()
                    .item(match phase.get() {
                        "schedule" => 1,
                        "output" => 2,
                        _ => 0,
                    })
                    .and_then(|page| page.downcast::<adw::ViewStackPage>().ok())
                {
                    page.set_needs_attention(true);
                }
                return;
            }
        };
        self.saving.set(true);
        self.message.set_text("Saving schedule…");
        let editor = self.clone();
        let database = self.database.clone();
        let name = self.name.text().to_string();
        let path = PathBuf::from(self.source.text().as_str());
        let existing = self.existing.clone();
        let replaced = self.replaced.get();
        glib::spawn_future_local(async move {
            let result = relm4::spawn(async move {
                let mut database = database.lock().await; let now = crate::scheduler::manager::now(); let value = serde_json::to_value(configuration).map_err(|e| e.to_string())?;
                if let Some(job) = existing {
                    let current = database.jobs().await?.into_iter().find(|current| current.id == job.id).ok_or("The schedule was deleted.")?;
                    if current.revision != job.revision { return Err("The schedule changed while this editor was open. Reopen it before saving.".into()); }
                    if replaced { database.replace_job_report(&job.id, Some(&name), &path, &value, now).await?; }
                    else { database.update_job_options(&job.id, &name, &value, now).await?; }
                } else { database.create_job(&name, &path, &value, true, now).await?; }
                Ok::<_, String>(())
            }).await;
            editor.saving.set(false);
            match result {
                Ok(Ok(())) => {
                    if let Some(window) = editor.window.upgrade() {
                        window.close();
                    }
                    (editor.saved)();
                }
                Ok(Err(error)) => editor.message.set_text(&error),
                Err(error) => editor.message.set_text(&error.to_string()),
            }
        });
    }
}

/// Identifies only exact cron shapes emitted by friendly controls, preserving custom syntax.
fn friendly_cron(expression: &str) -> Option<(&'static str, u32, u32, String)> {
    let fields: Vec<_> = expression.split_whitespace().collect();
    if fields.len() != 5 {
        return None;
    }
    let minute = fields[0].parse::<u32>().ok().filter(|value| *value < 60)?;
    if fields[1..] == ["*", "*", "*", "*"] {
        return Some(("hourly", 0, minute, String::new()));
    }
    let hour = fields[1].parse::<u32>().ok().filter(|value| *value < 24)?;
    if fields[2..] == ["*", "*", "*"] {
        return Some(("daily", hour, minute, String::new()));
    }
    if fields[2] == "*"
        && fields[3] == "*"
        && ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"].contains(&fields[4])
    {
        return Some(("weekly", hour, minute, fields[4].into()));
    }
    if fields[3] == "*" && fields[4] == "*" {
        let day = fields[2]
            .parse::<u32>()
            .ok()
            .filter(|day| (1..=31).contains(day))?;
        return Some(("monthly", hour, minute, day.to_string()));
    }
    None
}

#[cfg(test)]
mod tests {
    /// Reopening a friendly schedule should restore its controls without changing custom cron.
    #[test]
    fn friendly_schedule_detection_preserves_custom_expressions() {
        for (expression, kind, hour, minute, day) in [
            ("15 * * * *", "hourly", 0, 15, ""),
            ("30 14 * * *", "daily", 14, 30, ""),
            ("45 17 * * FRI", "weekly", 17, 45, "FRI"),
            ("0 18 28 * *", "monthly", 18, 0, "28"),
        ] {
            assert_eq!(
                super::friendly_cron(expression),
                Some((kind, hour, minute, day.into())),
                "Friendly rule should restore its exact time/day: {expression}"
            );
        }
        // Ranges, steps, numeric weekdays and combined restrictions belong to
        // the custom editor. Simplifying these could silently change a schedule.
        for expression in [
            "*/5 * * * *",
            "0 9 * * MON-FRI",
            "0 9 1 * MON",
            "0 9 * * 1",
            "60 9 * * *",
            "0 24 * * *",
        ] {
            assert!(
                super::friendly_cron(expression).is_none(),
                "Custom cron must remain literal: {expression}"
            );
        }
    }
}

/// Builds a themed numeric row used only by its applicable frequency.
fn spin_row(parent: &gtk::Box, title: &str, min: f64, max: f64, value: f64) -> adw::SpinRow {
    let row = adw::SpinRow::with_range(min, max, 1.0);
    row.set_title(title);
    row.set_value(value);
    append_row(parent, &row);
    row
}
/// Hides the complete boxed row, not merely its interactive child.
fn set_row_visible(row: &impl IsA<gtk::Widget>, visible: bool) {
    if let Some(parent) = row.as_ref().parent() {
        parent.set_visible(visible);
    }
}
/// Creates a focused modal options window with client-side header and a single Done action.
fn options_window(parent: &gtk::Window, title: &str) -> (gtk::Window, gtk::Box) {
    let window = gtk::Window::builder()
        .application(&relm4::main_application())
        .transient_for(parent)
        .modal(true)
        .title(title)
        .default_width(540)
        .default_height(380)
        .hide_on_close(true)
        .build();
    let header = adw::HeaderBar::new();
    let done = gtk::Button::with_label("Done");
    done.add_css_class("suggested-action");
    header.pack_end(&done);
    window.set_titlebar(Some(&header));
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.set_margin_top(20);
    body.set_margin_bottom(20);
    body.set_margin_start(20);
    body.set_margin_end(20);
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&body)
        .build();
    window.set_child(Some(&scroll));
    done.connect_clicked({
        let window = window.downgrade();
        move |_| {
            if let Some(window) = window.upgrade() {
                window.set_widget_name("validate-schedule-options");
                window.close();
            }
        }
    });
    (window, body)
}
/// Seeds fixed entries from the report while automatic values remain an explicit user choice.
fn default_value(prompt: &crate::state::ReportPrompt) -> String {
    match &prompt.data_type {
        PromptDataType::String(config) => config.default_value.clone().unwrap_or_default(),
        PromptDataType::Number(config) => config.default_value.clone().unwrap_or_default(),
        PromptDataType::Date(config) => config.default_value.clone().unwrap_or_default(),
        PromptDataType::Time(config) => config.default_value.clone().unwrap_or_default(),
        PromptDataType::DateTime(_) => String::new(),
        PromptDataType::PredefinedValues(config) => {
            config.values.first().cloned().unwrap_or_default()
        }
    }
}
