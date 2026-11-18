//! Schedule creation/reconfiguration with a frozen report and per-occurrence prompt rules.

use crate::application_database::jobs::Model;
use crate::application_services::SharedDatabase;
use crate::scheduler::{configuration::*, recurrence::{ScheduleRule, ScheduleTimezone}};
mod controls;
mod file_panel;
mod prompt_row;
mod selections;
use crate::state::ReportDefinition;
use crate::ui::blueprint::prompt_dialog::AkhTimePromptInput;
use adw::prelude::*;
use controls::{Choice, append_row, entry_row, page};
use file_panel::FilePanel;
use relm4::gtk::{self, glib};
use selections::{SelectionGrid, cron_list, month_warning};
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
    timezone: Choice,
    fixed_timezone: Choice,
    pattern: adw::EntryRow,
    pattern_error: gtk::Label,
    interval: adw::SpinRow,
    time: AkhTimePromptInput,
    hours: SelectionGrid,
    days: SelectionGrid,
    save_button: gtk::Button,
    invalid_saved: Cell<bool>,
    minute: adw::SpinRow,
    monthday: adw::SpinRow,
    months: SelectionGrid,
    once: adw::EntryRow,
    schedule_help: gtk::Label,
    missed: Choice,
    avoid_collisions: adw::SwitchRow,
    prompt_summary: gtk::Label,
    report_validation: gtk::Label,
    report_choice_error: gtk::Label,
    schema_error: gtk::Label,
    schedule_warnings: BTreeMap<String, gtk::Label>,
    run_window: gtk::Window,
    run_message: gtk::Label,
    report_summary: adw::ActionRow,
    tabs: adw::ViewStack,
    switcher: adw::ViewSwitcher,
    output_type: Choice,
    output_host: gtk::Box,
    output_panel: RefCell<Option<Rc<FilePanel>>>,
    prompts: gtk::Box,
    schema: Choice,
    values: RefCell<Vec<prompt_row::PromptRow>>,
    report: RefCell<Option<ReportDefinition>>,
    replaced: Cell<bool>,
    saving: Cell<bool>,
    loading: Cell<bool>,
    import_overlay: gtk::CenterBox,
    import_content: adw::ToolbarView,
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
        .default_height(740)
        .build();
    let header = adw::HeaderBar::new();
    parent.group().add_window(&window);
    header.set_show_start_title_buttons(false);
    header.set_show_end_title_buttons(false);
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
    let strip = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    strip.add_css_class("schedule-tab-strip");
    switcher.set_hexpand(true);
    switcher.set_margin_top(8);
    switcher.set_margin_bottom(8);
    strip.append(&switcher);
    content.add_top_bar(&strip);
    install_tab_strip_style();
    let report_body = page(&tabs, "report", "Report", "text-x-generic-symbolic");
    let name = entry_row(
        &report_body,
        "Schedule Name",
        "A name for this scheduled report",
    );
    let source = gtk::Entry::new();
    let report_summary = adw::ActionRow::builder()
        .title("Report")
        .subtitle("Choose a report. A frozen copy will be retained.")
        .build();
    report_summary.set_use_markup(false);
    report_summary.set_subtitle_lines(0);
    let browse = gtk::Button::with_label("Choose Report…");
    browse.set_valign(gtk::Align::Center);
    report_summary.add_suffix(&browse);
    append_row(&report_body, &report_summary);
    let parameter_card = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    parameter_card.add_css_class("card");
    let labels = gtk::Box::new(gtk::Orientation::Vertical, 4);
    labels.set_hexpand(true);
    labels.set_margin_top(12);
    labels.set_margin_bottom(12);
    labels.set_margin_start(12);
    let title = gtk::Label::new(Some("Set prompt parameters"));
    title.set_xalign(0.0);
    let prompt_summary = gtk::Label::new(Some("Choose a report first"));
    prompt_summary.set_xalign(0.0);
    prompt_summary.set_ellipsize(gtk::pango::EllipsizeMode::End);
    prompt_summary.set_width_chars(1);
    labels.append(&title);
    labels.append(&prompt_summary);
    parameter_card.append(&labels);
    let run_options = gtk::Button::from_icon_name("emblem-system-symbolic");
    run_options.set_tooltip_text(Some("Set prompt parameters"));
    run_options.set_valign(gtk::Align::Center);
    run_options.set_margin_end(12);
    parameter_card.append(&run_options);
    report_body.append(&parameter_card);
    let (run_window, run_body) = options_window(&window, "Run Options");
    let schema = Choice::new(
        &report_body,
        "Schema",
        &[("report-default", "Use report default")],
    );
    schema.set_visible(false);
    let prompts = gtk::Box::new(gtk::Orientation::Vertical, 12);
    run_body.append(&prompts);
    let run_message = gtk::Label::new(None);
    run_message.set_wrap(true);
    run_message.add_css_class("error");
    run_body.append(&run_message);
    let schedule_body = page(&tabs, "schedule", "Schedule", "appointment-soon-symbolic");
    let timezone_card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    timezone_card.set_widget_name("schedule-card");
    schedule_body.append(&timezone_card);
    let timezone = Choice::new(
        &timezone_card,
        "Time basis",
        &[
            ("local", "Use my timezone"),
            ("fixed", "Use fixed timezone"),
        ],
    );
    timezone
        .row
        .set_subtitle("Use my timezone follows local clock changes; fixed timezone keeps its selected zone.");
    let zone_names = chrono_tz::TZ_VARIANTS.iter().map(|zone| zone.name()).collect::<Vec<_>>();
    let zone_options = zone_names.iter().map(|name| (*name, *name)).collect::<Vec<_>>();
    let fixed_timezone = Choice::new(&timezone_card, "Fixed timezone", &zone_options);
    fixed_timezone.row.set_enable_search(true);
    fixed_timezone.row.set_search_match_mode(gtk::StringFilterMatchMode::Substring);
    let local_zone = glib::TimeZone::local().identifier().to_string();
    if !fixed_timezone.set_active_id(Some(&local_zone)) {
        fixed_timezone.append(Some(&local_zone), &local_zone);
        fixed_timezone.set_active_id(Some(&local_zone));
    }
    let zone_help = gtk::Button::from_icon_name("help-about-symbolic");
    zone_help.set_tooltip_text(Some("Explain time zones"));
    zone_help.add_css_class("flat");
    timezone.row.add_suffix(&zone_help);
    let (zone_help_window, zone_help_body) = options_window(&window, "Schedule Time Zones");
    for (title, text) in [
        ("Schedule time zones", "Choose whether the schedule follows your computer or stays in a selected timezone."),
        ("Use my timezone", "Runs at your chosen local time, including after travel or daylight saving changes.\n\nExample: a 9 AM schedule runs at 9 AM in New York. After moving to Chicago, it runs at 9 AM in Chicago."),
        ("Use fixed timezone", "Runs at the chosen time in the selected timezone, wherever your computer is located.\n\nExample: 9 AM America/New_York runs at 8 AM when your computer is in Chicago. Daylight saving rules for New York still apply.")
    ] {
        let heading = gtk::Label::new(Some(title));
        heading.add_css_class("heading");
        heading.set_xalign(0.0);
        zone_help_body.append(&heading);
        let text = gtk::Label::new(Some(text));
        text.set_wrap(true);
        text.set_xalign(0.0);
        zone_help_body.append(&text);
    }
    zone_help.connect_clicked({
        let zone_help_window = zone_help_window.clone();
        move |_| zone_help_window.present()
    });
    let frequency_body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    frequency_body.add_css_class("card");
    schedule_body.append(&frequency_body);
    let frequency = Choice::new(
        &frequency_body,
        "Frequency",
        &[
            ("interval", "Every N minutes"),
            ("hourly", "Hourly"),
            ("daily", "Daily"),
            ("monthly", "Monthly"),
            ("cron", "Custom cron"),
        ],
    );
    frequency.set_active_id(Some("daily"));
    let interval = spin_row(&frequency_body, "Every (minutes)", 1.0, 1439.0, 15.0);
    let hours = SelectionGrid::new(
        "Hours of the day",
        &(0..24).map(|hour| format!("{hour:02}")).collect::<Vec<_>>(),
        6,
    );
    frequency_body.append(&hours.view);
    let days = SelectionGrid::new(
        "Days of the week",
        &["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].map(str::to_owned),
        7,
    );
    frequency_body.append(&days.view);
    let months = SelectionGrid::new("Months", &[
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"
    ].map(String::from), 6);
    frequency_body.append(&months.view);
    let monthday = spin_row(&frequency_body, "Day of month", 1.0, 31.0, 1.0);
    let time = AkhTimePromptInput::from_config(
        &crate::state::PromptTimeConfig {
            default_value: Some("09:00".into()),
            time_format: "HH:mm".into(),
        },
        None,
    );
    time.widget().set_margin_start(12);
    time.widget().set_margin_end(12);
    time.widget().set_margin_top(8);
    time.widget().set_margin_bottom(12);
    // This instance has a surrounding schedule label, so hide its empty prompt title.
    if let Some(title) = time.widget().first_child() {
        title.set_visible(false);
    }
    let time_heading = gtk::Label::new(Some("Time"));
    time_heading.set_xalign(0.0);
    time_heading.set_margin_start(12);
    time_heading.set_margin_top(12);
    frequency_body.append(&time_heading);
    frequency_body.append(time.widget());
    let minute = spin_row(&frequency_body, "Minute", 0.0, 59.0, 0.0);
    let once = entry_row(&frequency_body, "Date and time", "2026-12-01T09:00:00");
    let pattern = entry_row(
        &frequency_body,
        "Cron expression",
        "Five fields: minute hour day month weekday",
    );
    pattern.set_text("0 9 * * *");
    let pattern_error = gtk::Label::new(None);
    pattern_error.add_css_class("error");
    pattern_error.set_xalign(0.0);
    pattern_error.set_wrap(true);
    pattern_error.set_margin_start(12);
    pattern_error.set_margin_end(12);
    pattern_error.set_margin_bottom(12);
    frequency_body.append(&pattern_error);
    let schedule_help = gtk::Label::new(None);
    schedule_help.set_wrap(true);
    schedule_help.set_xalign(0.0);
    schedule_help.set_selectable(true);
    let next_group = adw::PreferencesGroup::builder()
        .title("Next Scheduled Runs")
        .build();
    next_group.add(&schedule_help);
    schedule_body.append(&next_group);
    let mut child = frequency_body.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        widget.remove_css_class("boxed-list");
    }
    let missed = Choice::new(
        &schedule_body,
        "Missed Runs",
        &[("skip", "Skip"), ("latest", "Run Last"), ("all", "Run All")],
    );
    let avoid_collisions = adw::SwitchRow::builder()
        .title("Avoid output collisions")
        .active(true)
        .build();
    append_row(&schedule_body, &avoid_collisions);
    if let Some(wrapper) = missed.row.parent() {
        schedule_body.reorder_child_after(&wrapper, timezone.row.parent().as_ref());
        if let Some(collision_wrapper) = avoid_collisions.parent() {
            schedule_body.reorder_child_after(&collision_wrapper, Some(&wrapper));
        }
    }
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
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&content));
    let import_overlay = gtk::CenterBox::builder().hexpand(true).vexpand(true).visible(false).build();
    import_overlay.add_css_class("schedule-import-backdrop");
    let import_card = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    import_card.add_css_class("card");
    import_card.set_valign(gtk::Align::Center);
    import_card.set_margin_start(24);
    import_card.set_margin_end(24);
    let spinner = gtk::Spinner::builder().spinning(true).width_request(32).height_request(32).margin_start(24).margin_top(24).margin_bottom(24).build();
    import_card.append(&spinner);
    let labels = gtk::Box::new(gtk::Orientation::Vertical, 8);
    labels.set_margin_top(24); labels.set_margin_bottom(24); labels.set_margin_end(24);
    let title = gtk::Label::new(Some("Importing report"));
    title.add_css_class("heading"); title.set_xalign(0.0);
    labels.append(&title);
    let description = gtk::Label::new(Some("Importing a copy of the report. This may take a few seconds."));
    description.set_wrap(true); description.set_max_width_chars(42); description.set_xalign(0.0);
    labels.append(&description);
    import_card.append(&labels);
    import_overlay.set_center_widget(Some(&import_card));
    overlay.add_overlay(&import_overlay);
    window.set_child(Some(&overlay));
    for widget in [time.widget()] {
        widget.set_margin_start(12);
        widget.set_margin_end(12);
        widget.set_margin_top(8);
        widget.set_margin_bottom(12);
    }
    switcher.set_sensitive(false);
    for name in ["schedule", "output"] {
        if let Some(child) = tabs.child_by_name(name) { child.set_sensitive(false); }
    }
    let report_validation = input_error_after(&report_body, &name.parent().unwrap());
    let report_choice_error = input_error_after(&report_body, &report_summary.parent().unwrap());
    let schema_error = input_error_after(&report_body, &schema.row.parent().unwrap());
    let schedule_warnings = [
        ("hours", hours.view.upcast_ref::<gtk::Widget>()),
        ("days", days.view.upcast_ref::<gtk::Widget>()),
        ("months", months.view.upcast_ref::<gtk::Widget>()),
        ("interval", interval.upcast_ref::<gtk::Widget>()),
        ("monthday", monthday.upcast_ref::<gtk::Widget>()),
        ("minute", minute.upcast_ref::<gtk::Widget>()),
        ("time", time.widget().upcast_ref::<gtk::Widget>()),
        ("timezone", fixed_timezone.row.upcast_ref::<gtk::Widget>()),
    ].into_iter().map(|(name, widget)| (name.to_owned(), controls::input_warning(widget))).collect();
    let editor = Rc::new(Editor {
        window: window.downgrade(),
        database,
        existing: existing.as_ref().map(|(job, _)| job.clone()),
        name,
        source,
        frequency,
        timezone,
        fixed_timezone,
        pattern,
        pattern_error,
        interval,
        time,
        hours,
        days,
        save_button: save.clone(),
        invalid_saved: Cell::new(false),
        minute,
        monthday,
        months,
        once,
        schedule_help,
        missed,
        avoid_collisions,
        prompt_summary,
        report_validation,
        report_choice_error,
        schema_error,
        schedule_warnings,
        run_window,
        run_message,
        report_summary,
        tabs,
        switcher,
        output_type,
        output_host,
        output_panel: RefCell::new(None),
        prompts,
        schema,
        values: RefCell::new(Vec::new()),
        report: RefCell::new(None),
        replaced: Cell::new(false),
        saving: Cell::new(false),
        loading: Cell::new(false),
        import_overlay,
        import_content: content,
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
                editor.schema_override(report)?;
                crate::ui::blueprint::prompt_dialog::scheduled_values::resolve(
                    &crate::app::used_prompts(report),
                    &editor.prompt_rules(),
                    crate::scheduler::manager::now(),
                )
            });
            if let Some(Err(error)) = result {
                editor.run_message.set_text("");
                glib::Propagation::Stop
            } else {
                editor.run_message.set_text("");
                glib::Propagation::Proceed
            }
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
    editor.avoid_collisions.connect_active_notify({
        let editor = Rc::downgrade(&editor);
        move |_| { if let Some(editor) = editor.upgrade() { editor.preview(); } }
    });
    editor.tabs.connect_visible_child_notify({
        let editor = Rc::downgrade(&editor);
        move |tabs| {
            if let Some(editor) = editor.upgrade() {
                if editor.report.borrow().is_none() && tabs.visible_child_name().as_deref() != Some("report") {
                    tabs.set_visible_child_name("report");
                }
            }
        }
    });
    editor.frequency.connect_changed({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if let Some(editor) = editor.upgrade() {
                if !editor.loading.get() {
                    // Each frequency starts fresh; hidden controls must not
                    // resurrect old settings when the user switches back.
                    editor.hours.set_values(&(0..24).collect::<Vec<_>>());
                    editor.days.set_values(&(0..7).collect::<Vec<_>>());
                    editor.months.set_values(&(0..12).collect::<Vec<_>>());
                    editor.time.set_text("09:00");
                    editor.minute.set_value(0.0);
                    editor.monthday.set_value(1.0);
                    editor.interval.set_value(15.0);
                    editor.pattern.set_text("0 9 * * *");
                }
                editor.preview();
            }
        }
    });
    for widget in [&editor.missed, &editor.timezone, &editor.fixed_timezone] {
        widget.connect_changed({
            let editor = Rc::downgrade(&editor);
            move |_| {
                if let Some(editor) = editor.upgrade() {
                    editor.preview();
                }
            }
        });
    }
    editor.name.connect_changed({
        let editor = Rc::downgrade(&editor);
        move |_| { if let Some(editor) = editor.upgrade() { editor.preview(); } }
    });
    editor.schema.connect_changed({
        let editor = Rc::downgrade(&editor);
        move |_| { if let Some(editor) = editor.upgrade() { editor.preview(); } }
    });
    editor.pattern.connect_changed({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if let Some(editor) = editor.upgrade() {
                editor.preview();
            }
        }
    });
    for widget in [&editor.interval, &editor.minute, &editor.monthday] {
        // Read edits as well as arrow changes so typed dates update their
        // warning immediately, before GtkSpinRow commits on focus loss.
        widget.connect_changed({
            let editor = Rc::downgrade(&editor);
            move |_| {
                if let Some(editor) = editor.upgrade() {
                    editor.preview();
                }
            }
        });
        widget.connect_value_notify({
            let editor = Rc::downgrade(&editor);
            move |_| {
                if let Some(editor) = editor.upgrade() {
                    editor.preview();
                }
            }
        });
    }
    for selection in [&editor.hours, &editor.days, &editor.months] {
        selection.connect_changed({
            let editor = Rc::downgrade(&editor);
            move || {
                if let Some(editor) = editor.upgrade() {
                    editor.preview();
                }
            }
        });
    }
    editor.time.connect_content_changed_listener({
        let editor = Rc::downgrade(&editor);
        move || {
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
    window.connect_close_request({
        let editor = Rc::downgrade(&editor);
        move |_| {
            if editor.upgrade().is_some_and(|editor| editor.saving.get()) {
                glib::Propagation::Stop
            } else {
                if let Some(editor) = editor.upgrade() {
                    editor.load_generation.set(editor.load_generation.get().wrapping_add(1));
                }
                glib::Propagation::Proceed
            }
        }
    });
    window.connect_destroy({
        let run = editor.run_window.clone();
        move |_| {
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
                editor.invalid_saved.set(true);
                save.set_sensitive(false);
            }
        }
        editor.load_report(path, false);
    }
    editor.preview();
    // Refresh local previews after clock/timezone changes without changing the
    // captured basis or silently moving the job's UTC execution times.
    glib::timeout_add_seconds_local(5, {
        let editor = Rc::downgrade(&editor);
        move || {
            let Some(editor) = editor.upgrade() else {
                return glib::ControlFlow::Break;
            };
            editor.preview();
            glib::ControlFlow::Continue
        }
    });

    window.present();
}

impl Editor {
    /// Collects concrete/automatic rules identically for focused validation and final save.
    fn prompt_rules(&self) -> BTreeMap<String, PromptRule> {
        self.values
            .borrow()
            .iter()
            .map(|row| (row.name.clone(), row.rule()))
            .collect()
    }
    /// Checks a selection against runtime connection settings rather than trusting a saved/UI list.
    fn schema_override(&self, report: &ReportDefinition) -> Result<Option<String>, String> {
        let id = self
            .schema
            .active_id()
            .ok_or("Choose an available schema in Run Options.")?;
        let schema = id.strip_prefix("schema:").map(str::to_owned);
        let profiles = crate::app_settings::PreferenceStore::open()?
            .settings()
            .connection_profiles
            .clone();
        crate::scheduler::runner::apply_schema_override(
            &mut report.clone(),
            schema.as_deref(),
            &profiles,
        )?;
        Ok(schema)
    }

    /// Opens a native file picker and rebuilds prompt/query/page-set options for the chosen report.
    fn choose_report(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let editor = self.clone();
        glib::spawn_future_local(async move {
            let dialog = gtk::FileDialog::builder()
                .title("Choose Report")
                .build();
            // Read the shared setting when opening the picker, so reports
            // opened in the main window since this editor opened are reflected.
            if let Ok(store) = crate::app_settings::PreferenceStore::open() {
                if let Some(folder) = store.settings().files.last_open_report_dir.as_deref()
                    .map(str::trim).filter(|folder| !folder.is_empty())
                    .map(PathBuf::from).filter(|folder| folder.is_dir()) {
                    dialog.set_initial_folder(Some(&gtk::gio::File::for_path(folder)));
                }
            }
            if let Ok(file) = dialog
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
        self.import_content.set_sensitive(false);
        self.import_overlay.set_visible(true);
        self.save_button.set_sensitive(false);
        let generation = self.load_generation.get().wrapping_add(1);
        self.load_generation.set(generation);
        let editor = self.clone();
        glib::spawn_future_local(async move {
            // Begin expensive work only after a frame containing the overlay
            // has painted. Fast imports cannot race ahead of popup presentation.
            if let Some(window) = editor.window.upgrade() {
                let (sender, mut receiver) = relm4::tokio::sync::oneshot::channel();
                let sender = Rc::new(RefCell::new(Some(sender)));
                window.add_tick_callback(move |_, clock| {
                    let sender = sender.clone();
                    let signal = Rc::new(RefCell::new(None));
                    let signal_copy = signal.clone();
                    let id = clock.connect_after_paint(move |clock| {
                        if let Some(sender) = sender.borrow_mut().take() { let _ = sender.send(()); }
                        if let Some(id) = signal_copy.borrow_mut().take() { clock.disconnect(id); }
                    });
                    *signal.borrow_mut() = Some(id);
                    glib::ControlFlow::Break
                });
                window.queue_draw();
                loop {
                    if editor.load_generation.get() != generation { return; }
                    match receiver.try_recv() {
                        Ok(()) => break,
                        Err(relm4::tokio::sync::oneshot::error::TryRecvError::Closed) => return,
                        Err(relm4::tokio::sync::oneshot::error::TryRecvError::Empty) => glib::timeout_future(std::time::Duration::from_millis(16)).await,
                    }
                }
            }
            if editor.load_generation.get() != generation { return; }
            let worker_path = path.clone();
            let loaded = gtk::gio::spawn_blocking(move || crate::report_storage::import_report(&worker_path)).await;
            if editor.load_generation.get() != generation {
                return;
            }
            match loaded {
                Ok(Ok(report)) => {
                    editor.switcher.set_sensitive(true);
                    for name in ["schedule", "output"] {
                        if let Some(child) = editor.tabs.child_by_name(name) { child.set_sensitive(true); }
                    }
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
                    editor.schema.remove_all();
                    editor.schema.append(
                        Some("report-default"),
                        &format!(
                            "Use report default ({})",
                            report
                                .selected_schema
                                .as_deref()
                                .unwrap_or("connection default")
                        ),
                    );
                    let settings = crate::app_settings::PreferenceStore::open();
                    let name = report
                        .connection_name
                        .as_deref()
                        .filter(|name| !name.is_empty())
                        .or_else(|| {
                            report
                                .queries
                                .first()
                                .and_then(|query| query.connection_name.as_deref())
                        });
                    let mut has_schemas = false;
                    if let Ok(store) = &settings {
                        if let Some(profile) = store
                            .settings()
                            .connection_profiles
                            .iter()
                            .find(|profile| Some(profile.name.as_str()) == name)
                        {
                            if profile.supports_schemas {
                                for schema in profile
                                    .schemas
                                    .iter()
                                    .filter(|schema| schema.enabled && !schema.name.is_empty())
                                {
                                    editor.schema.append(
                                        Some(&format!("schema:{}", schema.name)),
                                        schema.display_name(),
                                    );
                                    has_schemas = true;
                                }
                            }
                        }
                    }
                    let saved_schema = old.as_ref().and_then(|config| config.schema.as_deref());
                    let selected = saved_schema.map(|schema| format!("schema:{schema}"));
                    editor
                        .schema
                        .set_active_id(Some(selected.as_deref().unwrap_or("report-default")));
                    editor
                        .schema
                        .set_visible(crate::app::report_uses_selected_schema(&report) && (has_schemas || saved_schema.is_some()));
                    for prompt in &crate::app::used_prompts(&report) {
                        editor.values.borrow_mut().push(prompt_row::PromptRow::new(
                            &editor.prompts,
                            prompt,
                            old.as_ref().and_then(|configuration| {
                                configuration.prompts.get(&prompt.variable_name)
                            }),
                        ));
                    }
                    if crate::app::used_prompts(&report).is_empty() {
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
                Err(_) => editor.message.set_text("Report import stopped unexpectedly. Please try again."),
            }
            editor.loading.set(false);
            editor.import_overlay.set_visible(false);
            editor.import_content.set_sensitive(true);
            editor.preview();
        });
    }
    /// Reads the shared picker in minute resolution; invalid typed times cannot be saved.
    fn selected_time(&self) -> Result<(u32, u32), String> {
        let text = self.time.raw_value();
        if !self.time.check_validity() {
            return Err("Choose a valid time (HH:mm).".into());
        }
        let (hour, minute) = text.split_once(':').ok_or("Choose a valid time (HH:mm).")?;
        Ok((
            hour.parse().map_err(|_| "Invalid hour")?,
            minute.parse().map_err(|_| "Invalid minute")?,
        ))
    }
    /// Uses the bundled named-zone rules for both validation and preview conversion.
    fn selected_timezone(&self) -> Result<ScheduleTimezone, String> {
        if self.timezone.active_id().as_deref() == Some("local") { return Ok(ScheduleTimezone::local()); }
        ScheduleTimezone::parse(&self.fixed_timezone.active_id().ok_or("Choose a fixed timezone")?)
    }
    /// Restores a captured basis even after the computer has moved to a different timezone.
    fn select_fixed_timezone(&self, timezone: &str) {
        if !self.fixed_timezone.set_active_id(Some(timezone)) {
            self.fixed_timezone.append(Some(timezone), timezone);
            self.fixed_timezone.set_active_id(Some(timezone));
        }
    }
    /// Converts friendly controls to explicit UTC rules; the next-runs preview uses local display.
    fn rule(&self) -> Result<ScheduleRule, String> {
        let text = self.pattern.text();
        let text = text.trim();
        let cron = match self.frequency.active_id().as_deref().unwrap_or("cron") {
            "interval" => {
                return Ok(ScheduleRule::DailyInterval {
                    minutes: spin_number(&self.interval, 1, 1439)?,
                    timezone: if self.timezone.active_id().as_deref() == Some("local") { None } else { Some(self.selected_timezone()?.identifier()) },
                });
            }
            "hourly" => format!(
                "{} {} * * *",
                spin_number(&self.minute, 0, 59)?,
                cron_list(&self.hours.values(), 24).map_err(|_| "Select at least one hour.")?
            ),
            "daily" | "weekly" => {
                let (hour, minute) = self.selected_time()?;
                format!(
                    "{minute} {hour} * * {}",
                    cron_list(&self.days.values(), 7)
                        .map_err(|_| "Select at least one day of the week.")?
                )
            }
            "monthly" => {
                let (hour, minute) = self.selected_time()?;
                format!(
                    "{minute} {hour} {} {} *",
                    spin_number(&self.monthday, 1, 31)?,
                    if self.months.values().len() == 12 { "*".to_owned() } else {
                        let months = self.months.values();
                        if months.is_empty() { return Err("Select at least one month.".into()); }
                        months.iter().map(|month| (month + 1).to_string()).collect::<Vec<_>>().join(",")
                    }
                )
            }
            _ => text.to_owned(),
        };
        let rule = if self.timezone.active_id().as_deref() == Some("local") {
            ScheduleRule::CronLocal { expression: cron }
        } else {
            let timezone = self.fixed_timezone.active_id().ok_or("Choose a fixed timezone")?;
            if let Some(offset_seconds) = timezone.strip_prefix("offset:").and_then(|value| value.parse::<i32>().ok()) {
                ScheduleRule::CronFixedOffset { expression: cron, offset_seconds }
            } else if timezone == "UTC" {
                ScheduleRule::CronUtc { expression: cron }
            } else {
                ScheduleRule::CronTimezone { expression: cron, timezone }
            }
        };
        rule.validate()?;
        Ok(rule)
    }
    /// Shows both the recurrence meaning and upcoming occurrences in the current timezone.
    fn preview(&self) {
        let frequency = self.frequency.active_id().unwrap_or_default();
        self.timezone.set_visible(frequency != "interval");
        self.timezone.row.set_subtitle(
            if self.timezone.active_id().as_deref() == Some("local") {
                "Automatically adjust schedules based on timezone changes"
            } else {
                "Keep the schedule in its selected timezone"
            },
        );
        self.fixed_timezone.set_visible(
            self.timezone.active_id().as_deref() == Some("fixed"),
        );
        set_row_visible(&self.pattern, frequency == "cron");
        let cron_error = if frequency == "cron" {
            crate::scheduler::parse_cron(self.pattern.text().trim()).err()
        } else {
            None
        };
        self.pattern_error
            .set_text(cron_error.as_deref().unwrap_or(""));
        self.pattern_error.set_visible(cron_error.is_some());
        set_row_visible(&self.once, frequency == "once");
        set_row_visible(&self.interval, frequency == "interval");
        let timed = matches!(frequency.as_str(), "daily" | "weekly" | "monthly");
        self.time.widget().set_visible(timed);
        if let Some(label) = self.time.widget().prev_sibling() {
            label.set_visible(timed);
        }
        self.hours.view.set_visible(frequency == "hourly");
        self.days
            .view
            .set_visible(matches!(frequency.as_str(), "daily" | "weekly"));
        set_row_visible(&self.minute, frequency == "hourly");
        self.months.view.set_visible(frequency == "monthly");
        set_row_visible(&self.monthday, frequency == "monthly");
        self.monthday.set_subtitle(month_warning(
            self.monthday.text().trim().parse().unwrap_or(0),
        ));
        let output_valid = self.output_panel.borrow().as_ref().is_some_and(|panel| panel.folder_valid());
        self.save_button.set_sensitive(!self.saving.get() && !self.invalid_saved.get() && self.rule().is_ok() && output_valid);
        // Surface the blocked step even while the user is viewing another tab.
        if let Some(output) = self.tabs.child_by_name("output") {
            self.tabs.page(&output).set_needs_attention(self.report.borrow().is_some() && !output_valid);
        }
        self.save_button.set_tooltip_text(if self.report.borrow().is_none() {
            Some("Choose a report first")
        } else if !output_valid {
            Some("Choose an existing export folder on the Output tab")
        } else {
            None
        });
        self.avoid_collisions.set_subtitle(if self.avoid_collisions.is_active() {
            "Only run the most recent missed jobs for each output filename"
        } else {
            "Run all missed jobs, even if they write to the same filename"
        });
        set_row_visible(
            &self.avoid_collisions,
            self.missed.active_id().as_deref() == Some("all")
                && self.output_type.active_id().as_deref() == Some("file"),
        );
        if let Some(report) = self.report.borrow().as_ref() {
            let rules = self.prompt_rules();
            let resolved = crate::ui::blueprint::prompt_dialog::scheduled_values::resolve(
                &crate::app::used_prompts(report),
                &rules,
                crate::scheduler::manager::now(),
            );
            if resolved.is_err() {
                self.prompt_summary
                    .set_text("Required prompt parameters are missing");
                self.prompt_summary.add_css_class("error");
            } else {
                self.prompt_summary.remove_css_class("error");
                let text = rules
                    .iter()
                    .map(|(name, value)| {
                        format!(
                            "{} = {}",
                            crate::app::used_prompts(report).iter().find(|prompt| prompt.variable_name == *name).map(|prompt| prompt.prompt_message.clone()).unwrap_or_else(|| name.clone()),
                            match value {
                                PromptRule::Fixed(value) => value.as_str(),
                                PromptRule::Automatic => "Automatic",
                            }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                self.prompt_summary.set_text(if text.is_empty() {
                    "No prompt parameters required"
                } else {
                    &text
                });
                self.prompt_summary.set_tooltip_text(Some(&text));
            }
        }
        let result = (|| {
            let rule = self.rule()?;
            let mut text = rule.description()?;
            let mut at = crate::scheduler::manager::now();
            let mut found = false;
            for _ in 0..3 {
                if let Some(next) = rule.next_after(at)? {
                    found = true;
                    at = next;
                text.push_str(&format!(
                    "\n{}",
                    friendly_schedule_time(next, &self.selected_timezone()?)?
                ));
                }
            }
            if !found {
                text.push_str("\nNo future runs.");
            }
            Ok::<_, String>(text)
        })();
        self.schedule_help
            .set_text(&result.unwrap_or_default());
        self.validate_inputs();
    }
    /// Keeps required-input feedback and Save eligibility consistent across all editor steps.
    fn validate_inputs(&self) {
        let mut report_errors = Vec::new();
        let name_invalid = self.name.text().trim().is_empty();
        if name_invalid { self.name.add_css_class("error"); report_errors.push("Enter a schedule name.".to_owned()); }
        else { self.name.remove_css_class("error"); }
        self.report_validation.set_text(if name_invalid { "Enter a schedule name." } else { "" });
        self.report_validation.set_visible(name_invalid);
        let report = self.report.borrow();
        self.report_choice_error.set_text(if report.is_none() { "Choose a report." } else { "" });
        self.report_choice_error.set_visible(report.is_none());
        self.schema.set_visible(report.as_ref().is_some_and(crate::app::report_uses_selected_schema));
        self.schema_error.set_visible(false);
        if let Some(report) = report.as_ref() {
            let prompts = crate::ui::blueprint::prompt_dialog::scheduled_values::resolve(&crate::app::used_prompts(report), &self.prompt_rules(), crate::scheduler::manager::now());
            if let Err(error) = prompts { report_errors.push(error); }
            if let Err(error) = self.schema_override(report) { self.schema.row.add_css_class("error"); self.schema_error.set_text(&error); self.schema_error.set_visible(true); report_errors.push(error); }
            else { self.schema.row.remove_css_class("error"); }
        } else { report_errors.push("Choose a report.".into()); }
        let schedule_error = self.rule().err();
        let frequency = self.frequency.active_id().unwrap_or_default();
        let fields = [
            ("hours", self.hours.view.upcast_ref::<gtk::Widget>(), (frequency == "hourly" && self.hours.values().is_empty()).then(|| "Select at least one hour.".to_owned())),
            ("days", self.days.view.upcast_ref::<gtk::Widget>(), (matches!(frequency.as_str(), "daily" | "weekly") && self.days.values().is_empty()).then(|| "Select at least one day.".to_owned())),
            ("months", self.months.view.upcast_ref::<gtk::Widget>(), (frequency == "monthly" && self.months.values().is_empty()).then(|| "Select at least one month.".to_owned())),
            ("interval", self.interval.upcast_ref::<gtk::Widget>(), if frequency == "interval" { spin_number(&self.interval, 1, 1439).err() } else { None }),
            ("monthday", self.monthday.upcast_ref::<gtk::Widget>(), if frequency == "monthly" { spin_number(&self.monthday, 1, 31).err() } else { None }),
            ("minute", self.minute.upcast_ref::<gtk::Widget>(), if frequency == "hourly" { spin_number(&self.minute, 0, 59).err() } else { None }),
            ("time", self.time.widget().upcast_ref::<gtk::Widget>(), if matches!(frequency.as_str(), "daily" | "weekly" | "monthly") { self.selected_time().err() } else { None }),
            ("timezone", self.fixed_timezone.row.upcast_ref::<gtk::Widget>(), self.selected_timezone().err()),
        ];
        for (name, widget, error) in fields {
            if error.is_some() { widget.add_css_class("error"); } else { widget.remove_css_class("error"); }
            if let Some(label) = self.schedule_warnings.get(name) { controls::show_input_warning(label, error.as_deref()); }
        }
        // Cron already has its own warning immediately under the expression.
        if frequency == "cron" && crate::scheduler::parse_cron(self.pattern.text().trim()).is_err() { self.pattern.add_css_class("error"); }
        else { self.pattern.remove_css_class("error"); }

        let output_error = report.as_ref().and_then(|report| self.output_panel.borrow().as_ref().map(|panel| panel.validate_inputs(report).err()).unwrap_or_else(|| Some("Choose an output type.".into())));


        for (name, invalid) in [("report", !report_errors.is_empty()), ("schedule", schedule_error.is_some()), ("output", output_error.is_some())] {
            if let Some(child) = self.tabs.child_by_name(name) { self.tabs.page(&child).set_needs_attention(invalid); }
        }
        let reason = report_errors.first().cloned().or(schedule_error).or(output_error);
        self.save_button.set_sensitive(reason.is_none() && !self.saving.get() && !self.loading.get() && !self.invalid_saved.get());
        self.save_button.set_tooltip_text(reason.as_deref());
    }
    /// Restores typed options when editing, leaving their identities unchanged until save.
    fn apply(self: &Rc<Self>, configuration: &JobConfiguration) {
        let was_loading = self.loading.replace(true);
        match &configuration.schedule {
            ScheduleRule::CronUtc { expression } => {
                self.timezone.set_active_id(Some("fixed"));
                self.select_fixed_timezone("UTC");
                self.frequency.set_active_id(Some("cron"));
                self.pattern.set_text(expression);
                if let Some(fields) =
                    selections::friendly_fields(expression, configuration.frequency_hint.as_deref())
                {
                    self.time
                        .set_text(&format!("{:02}:{:02}", fields.hour, fields.minute));
                    self.minute.set_value(fields.minute as f64);
                    // Restore only the grid used by this saved frequency. A
                    // daily time must not turn the initially all-selected hour
                    // grid into a single-hour selection before Hourly is chosen.
                    if fields.kind == "hourly" {
                        self.hours.set_values(&fields.hours);
                    }
                    if matches!(fields.kind, "daily" | "weekly") {
                        self.days.set_values(&fields.days);
                    }
                    self.monthday.set_value(fields.monthday as f64);
                    self.months.set_values(&fields.months);
                    self.frequency
                        .set_active_id(Some(if fields.kind == "weekly" {
                            "daily"
                        } else {
                            fields.kind
                        }));
                }
            }
            ScheduleRule::CronLocal { expression } => {
                self.timezone.set_active_id(Some("local"));
                self.frequency.set_active_id(Some("cron"));
                self.pattern.set_text(expression);
                if let Some(fields) = selections::friendly_fields(expression, configuration.frequency_hint.as_deref()) {
                    self.time.set_text(&format!("{:02}:{:02}", fields.hour, fields.minute));
                    self.minute.set_value(fields.minute as f64);
                    if fields.kind == "hourly" { self.hours.set_values(&fields.hours); }
                    if matches!(fields.kind, "daily" | "weekly") { self.days.set_values(&fields.days); }
                    self.monthday.set_value(fields.monthday as f64);
                    self.months.set_values(&fields.months);
                    self.frequency.set_active_id(Some(if fields.kind == "weekly" { "daily" } else { fields.kind }));
                }
            }
            ScheduleRule::CronFixedOffset { expression, offset_seconds } => {
                self.timezone.set_active_id(Some("fixed"));
                let key = format!("offset:{offset_seconds}");
                if !self.fixed_timezone.set_active_id(Some(&key)) {
                    self.fixed_timezone.append(
                        Some(&key),
                        &format!("Saved ({})", crate::scheduler::recurrence::offset_label(*offset_seconds)),
                    );
                    self.fixed_timezone.set_active_id(Some(&key));
                }
                self.frequency.set_active_id(Some("cron"));
                self.pattern.set_text(expression);
                if let Some(fields) = selections::friendly_fields(expression, configuration.frequency_hint.as_deref()) {
                    self.time.set_text(&format!("{:02}:{:02}", fields.hour, fields.minute));
                    self.minute.set_value(fields.minute as f64);
                    if fields.kind == "hourly" { self.hours.set_values(&fields.hours); }
                    if matches!(fields.kind, "daily" | "weekly") { self.days.set_values(&fields.days); }
                    self.monthday.set_value(fields.monthday as f64);
                    self.months.set_values(&fields.months);
                    self.frequency.set_active_id(Some(if fields.kind == "weekly" { "daily" } else { fields.kind }));
                }
            }
            ScheduleRule::CronTimezone { expression, timezone } => {
                // A fixed named zone remains fixed even when it currently matches the OS zone.
                self.timezone.set_active_id(Some("fixed"));
                self.select_fixed_timezone(timezone);
                self.frequency.set_active_id(Some("cron"));
                self.pattern.set_text(expression);
                if let Some(fields) = selections::friendly_fields(expression, configuration.frequency_hint.as_deref()) {
                    self.time.set_text(&format!("{:02}:{:02}", fields.hour, fields.minute));
                    self.minute.set_value(fields.minute as f64);
                    if fields.kind == "hourly" { self.hours.set_values(&fields.hours); }
                    if matches!(fields.kind, "daily" | "weekly") { self.days.set_values(&fields.days); }
                    self.monthday.set_value(fields.monthday as f64);
                    self.months.set_values(&fields.months);
                    self.frequency.set_active_id(Some(if fields.kind == "weekly" { "daily" } else { fields.kind }));
                }
            }
            ScheduleRule::DailyInterval { minutes, timezone } => {
                self.frequency.set_active_id(Some("interval"));
                self.interval.set_value(*minutes as f64);
                if let Some(zone) = timezone { self.timezone.set_active_id(Some("fixed")); self.select_fixed_timezone(zone); }
                else { self.timezone.set_active_id(Some("local")); }
            }
            ScheduleRule::Interval { seconds, .. } => {
                self.frequency.set_active_id(Some("interval"));
                self.interval.set_value((seconds / 60) as f64);
            }
            ScheduleRule::Once { at } => {
                self.frequency
                    .append(Some("once"), "Existing one-time schedule");
                self.frequency.set_active_id(Some("once"));
                if let Ok(date) = self.selected_timezone().and_then(|zone| zone.at(*at)) {
                    self.once.set_text(&date.format("%Y-%m-%dT%H:%M:%S").unwrap_or_default());
                }
            }
        }
        self.missed.set_active_id(Some(match configuration.missed {
            MissedRunPolicy::Skip => "skip",
            MissedRunPolicy::Latest => "latest",
            MissedRunPolicy::All => "all",
        }));
        self.avoid_collisions
            .set_active(configuration.avoid_output_collisions);
        self.load_output(Some(&configuration.output));
        self.loading.set(was_loading);
    }
    /// Installs the selected output implementation's settings panel dynamically.
    fn load_output(self: &Rc<Self>, definition: Option<&crate::scheduler::outputs::OutputDefinition>) {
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
                let editor = Rc::downgrade(self);
                panel.connect_folder_changed(move || {
                    if let Some(editor) = editor.upgrade() { editor.preview(); }
                });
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
            let prompts = self.prompt_rules();
            let schema = self.schema_override(report)?;
            crate::ui::blueprint::prompt_dialog::scheduled_values::resolve(
                &crate::app::used_prompts(report),
                &prompts,
                crate::scheduler::manager::now(),
            )?;
            phase.set("schedule");
            let rule = self.rule()?;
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
                catch_up_selection: Some(CatchUpSelection::Newest),
                avoid_output_collisions: self.avoid_collisions.is_active(),
                prompts,
                schema,
                frequency_hint: self.frequency.active_id(),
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
            editor.preview();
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

/// Builds a themed numeric row used only by its applicable frequency.
fn spin_row(parent: &gtk::Box, title: &str, min: f64, max: f64, value: f64) -> adw::SpinRow {
    let row = adw::SpinRow::with_range(min, max, 1.0);
    row.set_title(title);
    row.set_value(value);
    append_row(parent, &row);
    row
}
/// Formats a schedule preview in plain language while leaving the exact timestamp available by tooltip.
fn friendly_schedule_time(timestamp: i64, zone: &ScheduleTimezone) -> Result<String, String> {
    let date = zone.at(timestamp)?;
    let now = zone.at(crate::scheduler::manager::now())?;
    let day_delta = civil_day_number(date.year(), date.month(), date.day_of_month())
        - civil_day_number(now.year(), now.month(), now.day_of_month());
    let clock = zone.format(timestamp, "%I:%M %p %Z")?;
    let clock = clock.strip_prefix('0').unwrap_or(&clock);
    let day = match day_delta {
        0 => "Today".to_owned(),
        1 => "Tomorrow".to_owned(),
        2..=6 => format!(
            "Next {}",
            date.format("%A").map_err(|error| error.to_string())?
        ),
        _ => format!(
            "{}, {} {}{}",
            date.format("%A").map_err(|error| error.to_string())?,
            date.format("%B").map_err(|error| error.to_string())?,
            date.day_of_month(),
            ordinal_suffix(date.day_of_month())
        ),
    };
    Ok(format!("{day} at {clock}"))
}
/// Selects the English ordinal suffix used in the preview's longer date form.
fn ordinal_suffix(day: i32) -> &'static str {
    match day % 100 {
        11..=13 => "th",
        _ => match day % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        },
    }
}
/// Converts a Gregorian date to a stable day index without crossing timezone or DST boundaries.
fn civil_day_number(year: i32, month: i32, day: i32) -> i32 {
    let year = year - i32::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let adjusted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * adjusted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era
}
/// Hides the complete boxed row, not merely its interactive child.
fn set_row_visible(row: &impl IsA<gtk::Widget>, visible: bool) {
    if let Some(parent) = row.as_ref().parent() {
        if parent.widget_name() == "schedule-group" { row.as_ref().set_visible(visible); } else { parent.set_visible(visible); }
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
    // Nested options share scheduler-local modality, including Run Options
    // and help windows, without blocking the main application window.
    parent.group().add_window(&window);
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
    scroll.set_propagate_natural_height(true);
    scroll.set_max_content_height(650);
    window.set_default_height(-1);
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
    let keys = gtk::EventControllerKey::new();
    let weak_window = window.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            if let Some(window) = weak_window.upgrade() { window.close(); }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    (window, body)
}

/// Installs one theme-aware tab-strip treatment while preserving platform header controls.
pub(super) fn install_tab_strip_style() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        if let Some(display) = gtk::gdk::Display::default() {
            let provider = gtk::CssProvider::new();
            provider.load_from_data(
                ".schedule-tab-strip { background-color: alpha(@window_fg_color, 0.045); } .schedule-import-backdrop { background-color: rgba(0, 0, 0, 0.35); }",
            );
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
}

/// Reads the visible numeric entry so Save cannot persist an older, uncommitted spin value.
fn spin_number(row: &adw::SpinRow, min: u32, max: u32) -> Result<u32, String> {
    row.text()
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|value| (min..=max).contains(value))
        .ok_or_else(|| format!("Enter a whole number between {min} and {max}."))
}

#[cfg(test)]
mod numeric_tests {
    use gtk::prelude::*;
    use relm4::gtk;
    /// Typing a date must affect validation before GtkSpinRow commits its numeric value.
    #[gtk::test]
    fn visible_numeric_edits_are_used_and_invalid_dates_are_rejected() {
        adw::init().unwrap();
        let row = adw::SpinRow::with_range(1.0, 31.0, 1.0);
        row.set_value(1.0);
        row.set_text("31");
        assert_eq!(
            super::spin_number(&row, 1, 31).unwrap(),
            31,
            "Save must use the visible date rather than an old committed value"
        );
        assert!(
            super::month_warning(super::spin_number(&row, 1, 31).unwrap()).contains("February")
        );
        row.set_text("32");
        assert!(super::spin_number(&row, 1, 31).is_err());
        row.set_text("");
        assert!(super::spin_number(&row, 1, 31).is_err());
    }
}

/// Uses today's selected time as the cadence origin, without postponing elapsed times.
/// Retains an existing cadence when neither its period nor displayed start changed.
fn interval_anchor(now: &glib::DateTime, hour: u32, minute: u32, seconds: i64, previous: Option<&ScheduleRule>) -> Result<i64, String> {
    let zone = now.timezone();
    let today = glib::DateTime::new(&zone, now.year(), now.month(), now.day_of_month(), hour as i32, minute as i32, 0.0).map_err(|error| error.to_string())?;
    if let Some(ScheduleRule::Interval { seconds: old_seconds, anchor }) = previous {
        let old = glib::DateTime::from_unix_utc(*anchor).and_then(|date| date.to_timezone(&zone)).map_err(|error| error.to_string())?;
        // A future-day anchor from the old editor is repaired when saved. An
        // unchanged historical anchor stays intact for intervals not dividing a day.
        if *old_seconds == seconds && old.hour() == hour as i32 && old.minute() == minute as i32 && *anchor <= today.to_unix() {
            return Ok(*anchor);
        }
    }
    Ok(today.to_unix())
}

#[cfg(test)]
mod interval_anchor_tests {
    use super::*;
    /// Saving after the selected minute must continue today's cadence, including midnight boundaries.
    #[test]
    fn elapsed_start_does_not_postpone_until_tomorrow() {
        for zone in ["UTC", "America/New_York", "Asia/Kathmandu"] {
            let zone = glib::TimeZone::from_identifier(Some(zone)).unwrap();
            for (hour, minute, expected_delay) in [(22, 55, 60), (0, 0, 60), (23, 40, 60)] {
                let now = glib::DateTime::new(&zone, 2026, 11, 17, 23, 40, 0.0).unwrap();
                let anchor = interval_anchor(&now, hour, minute, 60, None).unwrap();
                let rule = ScheduleRule::Interval { seconds: 60, anchor };
                assert_eq!(rule.next_after(now.to_unix()).unwrap(), Some(now.to_unix() + expected_delay), "An elapsed start must never defer a one-minute schedule to the next day");
            }
        }
    }
    /// A start later today is intentional, while old erroneous tomorrow anchors repair on save.
    #[test]
    fn future_start_and_saved_cadence_are_preserved_correctly() {
        let now = glib::DateTime::from_iso8601("2026-11-17T23:40:00Z", None).unwrap();
        let today = interval_anchor(&now, 22, 55, 60, None).unwrap();
        let broken = ScheduleRule::Interval { seconds: 60, anchor: today + 86400 };
        assert_eq!(interval_anchor(&now, 22, 55, 60, Some(&broken)).unwrap(), today);
        let old = ScheduleRule::Interval { seconds: 1020, anchor: today - 86400 };
        assert_eq!(interval_anchor(&now, 22, 55, 1020, Some(&old)).unwrap(), today - 86400, "Unchanged 17-minute schedules must retain their phase across days");
        assert_eq!(interval_anchor(&now, 22, 56, 1020, Some(&old)).unwrap(), today + 60, "Editing the start time must update the cadence");
        let future = interval_anchor(&now, 23, 50, 60, None).unwrap();
        assert_eq!(ScheduleRule::Interval { seconds: 60, anchor: future }.next_after(now.to_unix()).unwrap(), Some(now.to_unix() + 600));
    }
}

/// Places one input's warning directly below its card, never in a page-wide summary.
fn input_error_after(parent: &gtk::Box, input: &gtk::Widget) -> gtk::Label {
    let label = gtk::Label::builder().xalign(0.0).wrap(true).visible(false).build();
    label.add_css_class("error");
    parent.insert_child_after(&label, Some(input));
    label
}
