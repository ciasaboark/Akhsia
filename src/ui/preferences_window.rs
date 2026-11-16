use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::app_settings::{
    AppSettings, MINIMAP_DIFF_SENSITIVITY_MAX, MINIMAP_DIFF_SENSITIVITY_MIN, NullDisplayMode,
    PreferenceValue, TableMinimapMode, TableTextStylePreference,
};
use crate::appimage_desktop_integration::{
    has_desktop_integration, integration_status_text, is_appimage_build,
};

use super::font_style_widget::{
    TextStyleWidgetCapabilities, apply_text_style_patch_with_capabilities, build_text_style_widget,
};

/// Opens the application Preferences window.
pub(crate) fn show_preferences_window<F>(
    parent: &gtk::ApplicationWindow,
    settings: AppSettings,
    on_change: F,
    on_install_desktop_integration: impl Fn() + 'static,
    on_set_default_desktop_application: impl Fn() + 'static,
) where
    F: Fn(String, PreferenceValue) + 'static,
{
    let on_change = Rc::new(on_change);
    let on_install_desktop_integration = Rc::new(on_install_desktop_integration);
    let on_set_default_desktop_application = Rc::new(on_set_default_desktop_application);
    let window = gtk::Window::builder()
        .application(&relm4::main_application())
        .title("Preferences")
        .default_width(720)
        .default_height(560)
        .modal(true)
        .transient_for(parent)
        .build();

    let notebook = gtk::Notebook::new();
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);
    notebook.append_page(
        &build_reports_page(&settings, on_change.clone()),
        Some(&gtk::Label::new(Some("Reports"))),
    );
    notebook.append_page(
        &build_layouts_page(&settings, on_change.clone()),
        Some(&gtk::Label::new(Some("Layouts"))),
    );
    let scheduler_page = preferences_page();
    scheduler_page.append(&section_header("Scheduled Reports"));
    scheduler_page.append(&bool_preference_row(
        "Enable scheduler",
        "scheduler.enabled",
        settings.scheduler.enabled,
        on_change.clone(),
    ));
    scheduler_page.append(&bool_preference_row(
        "Enable system tray icon",
        "scheduler.tray_enabled",
        settings.scheduler.tray_enabled,
        on_change.clone(),
    ));
    scheduler_page.append(&bool_preference_row(
        "Start Akhsia at login",
        "scheduler.start_at_login",
        settings.scheduler.start_at_login,
        on_change.clone(),
    ));
    let explanation = gtk::Label::new(Some(
        "With a working tray icon, closing the main window keeps scheduling active. Otherwise, closing Akhsia stops scheduled jobs.",
    ));
    explanation.set_wrap(true);
    explanation.set_xalign(0.0);
    scheduler_page.append(&explanation);
    notebook.append_page(
        &scrolling_page(scheduler_page),
        Some(&gtk::Label::new(Some("Scheduler"))),
    );
    let notifications_page = preferences_page();
    notifications_page.append(&section_header("Scheduled Job Notifications"));
    for (label, key, value) in [
        (
            "When a job starts",
            "notifications.job_started",
            settings.notifications.job_started,
        ),
        (
            "When a job completes",
            "notifications.job_completed",
            settings.notifications.job_completed,
        ),
        (
            "When a job fails",
            "notifications.job_failed",
            settings.notifications.job_failed,
        ),
    ] {
        notifications_page.append(&bool_preference_row(label, key, value, on_change.clone()));
    }
    notebook.append_page(
        &scrolling_page(notifications_page),
        Some(&gtk::Label::new(Some("Notifications"))),
    );
    if is_appimage_build() {
        notebook.append_page(
            &build_desktop_integration_page(
                &settings,
                on_install_desktop_integration,
                on_set_default_desktop_application,
            ),
            Some(&gtk::Label::new(Some("Desktop Integration"))),
        );
    }

    window.set_child(Some(&notebook));
    install_preferences_escape_handler(&window);
    window.present();
}

/// Builds the Reports preferences page.
fn build_reports_page(
    settings: &AppSettings,
    on_change: Rc<dyn Fn(String, PreferenceValue)>,
) -> gtk::ScrolledWindow {
    let page = preferences_page();
    page.append(&section_header("Author Information"));
    page.append(&text_preference_row(
        "Author Name",
        Some("Used to pre-fill the Author field when creating a new report."),
        &settings.reports.default_author.name,
        "reports.default_author.name",
        on_change.clone(),
    ));
    page.append(&text_preference_row(
        "Author Contact",
        Some("Optional contact information for the report author or owner."),
        &settings.reports.default_author.contact,
        "reports.default_author.contact",
        on_change,
    ));
    scrolling_page(page)
}

/// Builds the Layouts preferences page.
fn build_layouts_page(
    settings: &AppSettings,
    on_change: Rc<dyn Fn(String, PreferenceValue)>,
) -> gtk::ScrolledWindow {
    let page = preferences_page();
    page.append(&section_header("Table Layout"));
    page.append(&subsection_header("Header Style"));
    page.append(&text_style_preference_row(
        "Custom Header Font",
        "view.table_layout.header.enabled",
        "view.table_layout.header.style",
        &settings.view.table_layout.header,
        on_change.clone(),
    ));

    page.append(&subsection_header("Body Style"));
    page.append(&text_style_preference_row(
        "Custom Body Font",
        "view.table_layout.body.enabled",
        "view.table_layout.body.style",
        &settings.view.table_layout.body,
        on_change.clone(),
    ));
    page.append(&bool_preference_row(
        "Alternate background colors",
        "view.table_layout.alternate_body_background_enabled",
        settings.view.table_layout.alternate_body_background_enabled,
        on_change.clone(),
    ));

    page.append(&subsection_header("Data Display"));
    page.append(&null_display_row(
        settings.view.table_layout.null_display,
        on_change.clone(),
    ));
    page.append(&subsection_header("Minimap"));
    page.append(&minimap_mode_row(
        settings.view.table_layout.minimap_mode,
        on_change.clone(),
    ));
    page.append(&minimap_diff_row(
        settings.view.table_layout.minimap_show_diff,
        settings.view.table_layout.minimap_diff_sensitivity,
        on_change,
    ));
    scrolling_page(page)
}

/// Builds the Desktop Integration preferences page.
fn build_desktop_integration_page(
    settings: &AppSettings,
    on_install_desktop_integration: Rc<dyn Fn()>,
    on_set_default_desktop_application: Rc<dyn Fn()>,
) -> gtk::ScrolledWindow {
    let page = preferences_page();
    page.append(&section_header("AppImage Desktop Integration"));
    page.append(&read_only_text_block(&integration_status_text(settings)));

    let button_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let install_button = gtk::Button::with_label("Install desktop integration");
    install_button.connect_clicked(move |_| {
        on_install_desktop_integration();
    });
    button_row.append(&install_button);

    if has_desktop_integration(settings) {
        let default_button = gtk::Button::with_label("Make default app for .akh files");
        default_button.connect_clicked(move |_| {
            on_set_default_desktop_application();
        });
        button_row.append(&default_button);
    }

    page.append(&button_row);
    scrolling_page(page)
}

/// Builds the common page container used by preference tabs.
fn preferences_page() -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 16);
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_margin_start(22);
    page.set_margin_end(22);
    page
}

/// Wraps a page in a vertical scroller.
fn scrolling_page(page: gtk::Box) -> gtk::ScrolledWindow {
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_child(Some(&page));
    scroller
}

/// Builds one section header.
fn section_header(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("title-3");
    label
}

/// Builds one subsection header.
fn subsection_header(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("heading");
    label
}

/// Builds a multi-line read-only text block for status and help text.
fn read_only_text_block(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}

/// Builds one text-entry preference row.
fn text_preference_row(
    title: &str,
    hint: Option<&str>,
    value: &str,
    key: &'static str,
    on_change: Rc<dyn Fn(String, PreferenceValue)>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 5);
    let label = gtk::Label::new(Some(title));
    label.set_xalign(0.0);
    label.add_css_class("heading");
    row.append(&label);

    let entry = gtk::Entry::new();
    entry.set_text(value);
    entry.connect_changed(move |entry| {
        on_change(
            key.to_string(),
            PreferenceValue::String(entry.text().to_string()),
        );
    });
    row.append(&entry);

    if let Some(hint) = hint {
        let hint_label = gtk::Label::new(Some(hint));
        hint_label.set_xalign(0.0);
        hint_label.set_wrap(true);
        hint_label.add_css_class("dim-label");
        hint_label.add_css_class("caption");
        row.append(&hint_label);
    }
    row
}

/// Builds one simple boolean preference row.
fn bool_preference_row(
    title: &str,
    key: &'static str,
    active: bool,
    on_change: Rc<dyn Fn(String, PreferenceValue)>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let check = gtk::CheckButton::with_label(title);
    check.set_active(active);
    check.connect_toggled(move |check| {
        on_change(key.to_string(), PreferenceValue::Bool(check.is_active()));
    });
    row.append(&check);
    row
}

/// Builds the combined checkbox and gear row for one text style preference.
fn text_style_preference_row(
    label: &str,
    enabled_key: &'static str,
    style_key: &'static str,
    preference: &TableTextStylePreference,
    on_change: Rc<dyn Fn(String, PreferenceValue)>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 10);
    row.set_hexpand(true);

    let header_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    header_row.set_hexpand(true);

    let check = gtk::CheckButton::with_label(label);
    check.set_active(preference.enabled);
    check.set_hexpand(true);
    header_row.append(&check);
    row.append(&header_row);

    let style_state = Rc::new(RefCell::new(preference.style.clone()));
    let style_widget = build_text_style_widget(
        &row,
        preference.style.clone(),
        TextStyleWidgetCapabilities::all(),
        {
            let style_state = style_state.clone();
            let on_change = on_change.clone();
            move |patch| {
                let mut style = style_state.borrow_mut();
                apply_text_style_patch_with_capabilities(
                    &mut style,
                    &patch,
                    TextStyleWidgetCapabilities::all(),
                );
                on_change(
                    style_key.to_string(),
                    PreferenceValue::TextStyle(style.clone()),
                );
            }
        },
    );
    style_widget.set_sensitive(preference.enabled);
    row.append(&style_widget);

    let background_row = color_preference_row(
        "Background color",
        preference.style.background_color.clone(),
        {
            let style_state = style_state.clone();
            let on_change = on_change.clone();
            let style_key = style_key.to_string();
            move |color| {
                style_state.borrow_mut().background_color = color;
                on_change(
                    style_key.clone(),
                    PreferenceValue::TextStyle(style_state.borrow().clone()),
                );
            }
        },
    );
    background_row.set_sensitive(preference.enabled);
    row.append(&background_row);

    check.connect_toggled({
        let on_change = on_change.clone();
        let style_widget = style_widget.clone();
        let background_row = background_row.clone();
        move |check| {
            let enabled = check.is_active();
            style_widget.set_sensitive(enabled);
            background_row.set_sensitive(enabled);
            on_change(enabled_key.to_string(), PreferenceValue::Bool(enabled));
        }
    });
    row
}

/// Builds one color selector row for preference pages.
fn color_preference_row(
    label: &str,
    current: String,
    on_change: impl Fn(String) + 'static,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_hexpand(true);

    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);

    let button = crate::ui::workspace::page_layout::common::color::new_color_button(false);
    button.set_rgba(&rgba_from_hex(&current));
    button.connect_rgba_notify(move |button| {
        on_change(hex_from_rgba(&button.rgba()));
    });
    row.append(&button);
    row
}

/// Builds the null display preference row.
fn null_display_row(
    current: NullDisplayMode,
    on_change: Rc<dyn Fn(String, PreferenceValue)>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 5);
    let title = gtk::Label::new(Some("Null Values"));
    title.set_xalign(0.0);
    title.add_css_class("heading");
    row.append(&title);

    let combo = gtk::ComboBoxText::new();
    combo.append(Some("literal_null"), "Show NULL");
    combo.append(Some("blank"), "Leave blank");
    combo.set_active_id(Some(match current {
        NullDisplayMode::LiteralNull => "literal_null",
        NullDisplayMode::Blank => "blank",
    }));
    combo.connect_changed(move |combo| {
        let value = match combo.active_id().as_deref() {
            Some("blank") => NullDisplayMode::Blank,
            _ => NullDisplayMode::LiteralNull,
        };
        on_change(
            String::from("view.table_layout.null_display"),
            PreferenceValue::NullDisplay(value),
        );
    });
    row.append(&combo);
    row
}

/// Builds the minimap type preference row.
fn minimap_mode_row(
    current: TableMinimapMode,
    on_change: Rc<dyn Fn(String, PreferenceValue)>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 5);
    let title = gtk::Label::new(Some("Type"));
    title.set_xalign(0.0);
    title.add_css_class("heading");
    row.append(&title);

    let combo = gtk::ComboBoxText::new();
    combo.append(Some("simplified"), "Simplified");
    combo.append(Some("true_layout"), "True layout");
    combo.set_active_id(Some(match current {
        TableMinimapMode::Simplified => "simplified",
        TableMinimapMode::TrueLayout => "true_layout",
    }));
    combo.connect_changed(move |combo| {
        let value = match combo.active_id().as_deref() {
            Some("true_layout") => TableMinimapMode::TrueLayout,
            _ => TableMinimapMode::Simplified,
        };
        on_change(
            String::from("view.table_layout.minimap_mode"),
            PreferenceValue::TableMinimapMode(value),
        );
    });
    row.append(&combo);
    row
}

/// Builds the minimap diff overlay preference row.
fn minimap_diff_row(
    show_diff: bool,
    sensitivity: f64,
    on_change: Rc<dyn Fn(String, PreferenceValue)>,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_hexpand(true);

    let check = gtk::CheckButton::with_label("Show Diff");
    check.set_active(show_diff);
    row.append(&check);

    let label = gtk::Label::new(Some("Sensitivity"));
    label.set_xalign(0.0);
    row.append(&label);

    let scale = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        MINIMAP_DIFF_SENSITIVITY_MIN,
        MINIMAP_DIFF_SENSITIVITY_MAX,
        0.01,
    );
    scale.set_hexpand(true);
    scale.set_draw_value(false);
    scale.set_sensitive(show_diff);
    scale.set_value(sensitivity.clamp(MINIMAP_DIFF_SENSITIVITY_MIN, MINIMAP_DIFF_SENSITIVITY_MAX));
    row.append(&scale);

    check.connect_toggled({
        let on_change = on_change.clone();
        let scale = scale.clone();
        move |check| {
            /*
             * The sensitivity value is still persisted while disabled. Only the
             * slider sensitivity changes, so re-enabling diff overlays restores
             * the user's previous threshold.
             */
            scale.set_sensitive(check.is_active());
            on_change(
                String::from("view.table_layout.minimap_show_diff"),
                PreferenceValue::Bool(check.is_active()),
            );
        }
    });

    scale.connect_value_changed(move |scale| {
        on_change(
            String::from("view.table_layout.minimap_diff_sensitivity"),
            PreferenceValue::Float(
                scale
                    .value()
                    .clamp(MINIMAP_DIFF_SENSITIVITY_MIN, MINIMAP_DIFF_SENSITIVITY_MAX),
            ),
        );
    });

    row
}

/// Installs Escape handling for closing the Preferences window.
fn install_preferences_escape_handler(window: &gtk::Window) {
    let key_controller = gtk::EventControllerKey::new();
    let window_for_key = window.clone();
    key_controller.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            window_for_key.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(key_controller);
}

/// Parses a CSS hex color into a GDK color.
fn rgba_from_hex(value: &str) -> gdk::RGBA {
    gdk::RGBA::parse(value).unwrap_or_else(|_| gdk::RGBA::new(0.0, 0.0, 0.0, 1.0))
}

/// Converts one GDK color into a CSS hex color.
fn hex_from_rgba(value: &gdk::RGBA) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (value.red().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.green().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.blue().clamp(0.0, 1.0) * 255.0).round() as u8
    )
}
