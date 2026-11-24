use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::gdk;

use crate::app_settings::{
    AppSettings, MINIMAP_DIFF_SENSITIVITY_MAX, MINIMAP_DIFF_SENSITIVITY_MIN, PreferenceValue,
    TableMinimapMode, TableTextStylePreference,
};
use crate::appimage_desktop_integration::{
    has_desktop_integration, integration_status_text, is_appimage_build,
};

use super::font_style_widget::{
    TextStyleWidgetCapabilities, apply_text_style_patch_with_capabilities, text_style_rows,
};
use super::workspace::page_layout::editor::panel_rows::card_row;
use super::format_preferences::build_formats_page;

/// Receives a changed preference: its key and the new value.
type OnChange = Rc<dyn Fn(String, PreferenceValue)>;

/// Presents the singleton independent, resizable, non-modal Preferences window.
///
/// Settings are grouped into cards on Reports, Table Layout, Formats, Scheduler and Notifications
/// pages, plus Desktop Integration for AppImage builds, following the GNOME preferences pattern.
pub(crate) fn show_preferences_window<F>(
    _parent: &gtk::ApplicationWindow,
    settings: AppSettings,
    on_change: F,
    on_install_desktop_integration: impl Fn() + 'static,
    on_set_default_desktop_application: impl Fn() + 'static,
) where
    F: Fn(String, PreferenceValue) + 'static,
{
    let application=relm4::main_application();
    if let Some(window)=application.windows().into_iter().find(|window|window.widget_name()=="akhsia-preferences") {
        window.present();
        return;
    }
    let on_change: OnChange = Rc::new(on_change);
    let dialog = adw::PreferencesWindow::builder()
        .application(&application)
        .title("Preferences")
        .default_width(900)
        .default_height(640)
        .resizable(true)
        .modal(false)
        .build();
    // Application ownership makes this discoverable without coupling its
    // lifetime or window-manager stacking to the main window.
    dialog.set_widget_name("akhsia-preferences");
    // Preferences is independent of both the main and scheduler window families.
    gtk::WindowGroup::new().add_window(&dialog);
    // Let libadwaita adapt navigation to the space available instead of
    // replacing its preferences shell with a fixed custom tab strip.
    dialog.set_search_enabled(true);
    dialog.add(&build_reports_page(&settings, &on_change));
    dialog.add(&build_table_layout_page(&settings, &on_change));
    // The Windows-style themes only make sense on Windows.
    if cfg!(windows) {
        dialog.add(&build_appearance_page(&settings, &on_change));
    }
    dialog.add(&build_formats_page(&settings.formats, on_change.clone()));
    dialog.add(&build_scheduler_page(&settings, &on_change));
    dialog.add(&build_notifications_page(&settings, &on_change));
    if is_appimage_build() {
        dialog.add(&build_desktop_integration_page(&settings, Rc::new(on_install_desktop_integration), Rc::new(on_set_default_desktop_application)));
    }
    dialog.present();
}

/// Builds the Reports preferences page.
fn build_reports_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder().title("Reports").icon_name("document-edit-symbolic").build();
    let group = adw::PreferencesGroup::builder()
        .title("Author Information")
        .description("Used to pre-fill the Author field when creating a new report. The contact is optional.")
        .build();
    group.add(&text_entry_row(
        "Author Name",
        &settings.reports.default_author.name,
        "reports.default_author.name",
        on_change,
    ));
    group.add(&text_entry_row(
        "Author Contact",
        &settings.reports.default_author.contact,
        "reports.default_author.contact",
        on_change,
    ));
    page.add(&group);
    page
}

/// Builds the Appearance page: a theme dropdown followed by sample controls.
fn build_appearance_page(_settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    use crate::windows_theme::{THEMES, apply, theme_index};

    let page = adw::PreferencesPage::builder()
        .title("Appearance")
        .icon_name("applications-graphics-symbolic")
        .build();
    let group = adw::PreferencesGroup::builder()
        .title("Theme")
        .description("Choose how Akhsia's controls look. The change applies immediately.")
        .build();
    let labels: Vec<&str> = THEMES.iter().map(|theme| theme.label).collect();
    let row = adw::ComboRow::builder()
        .title("Visual theme")
        .model(&gtk::StringList::new(&labels))
        .build();
    // Show the theme actually in effect (an AKHSIA_THEME override can differ from the saved one).
    row.set_selected(theme_index(&crate::windows_theme::current_id()) as u32);
    let on_change = on_change.clone();
    row.connect_selected_notify(move |row| {
        let id = THEMES.get(row.selected() as usize).map_or("default", |theme| theme.id);
        apply(id);
        on_change(String::from("appearance.theme"), PreferenceValue::String(id.to_string()));
    });
    group.add(&row);
    page.add(&group);
    page.add(&build_theme_preview());
    page
}

/// Builds a group of inert sample controls so the active theme can be judged at a glance.
/// Builds an inert menu button, including a submenu, so themes can be checked on menus.
fn build_preview_menu_button() -> gtk::MenuButton {
    let sub = gtk::gio::Menu::new();
    sub.append(Some("Accessories"), Some("preview.noop"));
    sub.append(Some("Start-up"), Some("preview.noop"));
    sub.append(Some("Windows Explorer"), Some("preview.noop"));
    let section = gtk::gio::Menu::new();
    section.append(Some("Arrange Icons"), Some("preview.noop"));
    section.append(Some("Paste"), Some("preview.disabled"));
    let menu = gtk::gio::Menu::new();
    menu.append_section(None, &section);
    menu.append_submenu(Some("New"), &sub);
    menu.append(Some("Properties"), Some("preview.noop"));
    let actions = gtk::gio::SimpleActionGroup::new();
    actions.add_action(&gtk::gio::SimpleAction::new("noop", None));
    let disabled = gtk::gio::SimpleAction::new("disabled", None);
    disabled.set_enabled(false);
    actions.add_action(&disabled);
    let button = gtk::MenuButton::builder().label("Menu").menu_model(&menu).build();
    button.insert_action_group("preview", Some(&actions));
    button
}

fn build_theme_preview() -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Preview")
        .description("These controls do nothing; they show how the selected theme draws each kind of widget.")
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.set_widget_name("theme-preview");

    // Buttons.
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.append(&gtk::Button::with_label("Button"));
    let default_button = gtk::Button::with_label("Default");
    default_button.add_css_class("suggested-action");
    buttons.append(&default_button);
    let destructive = gtk::Button::with_label("Delete");
    destructive.add_css_class("destructive-action");
    buttons.append(&destructive);
    let disabled = gtk::Button::with_label("Disabled");
    disabled.set_sensitive(false);
    buttons.append(&disabled);
    let toggle = gtk::ToggleButton::with_label("Toggle");
    toggle.set_active(true);
    buttons.append(&toggle);
    buttons.append(&build_preview_menu_button());
    body.append(&buttons);

    // Checks, radios and a switch.
    let toggles = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let checked = gtk::CheckButton::with_label("Checked");
    checked.set_active(true);
    toggles.append(&checked);
    toggles.append(&gtk::CheckButton::with_label("Unchecked"));
    let radio_on = gtk::CheckButton::with_label("Selected");
    let radio_off = gtk::CheckButton::with_label("Option");
    radio_off.set_group(Some(&radio_on));
    radio_on.set_active(true);
    toggles.append(&radio_on);
    toggles.append(&radio_off);
    let switch = gtk::Switch::new();
    switch.set_active(true);
    switch.set_valign(gtk::Align::Center);
    toggles.append(&switch);
    body.append(&toggles);

    // Text entry, spin button and dropdown.
    let inputs = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let entry = gtk::Entry::new();
    entry.set_text("Text entry");
    entry.set_hexpand(true);
    inputs.append(&entry);
    let spin = gtk::SpinButton::with_range(0.0, 100.0, 1.0);
    spin.set_value(42.0);
    inputs.append(&spin);
    inputs.append(&gtk::DropDown::from_strings(&["First choice", "Second choice", "Third choice"]));
    body.append(&inputs);

    // Slider and progress.
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    scale.set_value(60.0);
    scale.set_draw_value(false);
    body.append(&scale);
    let progress = gtk::ProgressBar::new();
    progress.set_fraction(0.45);
    body.append(&progress);

    // A list and a multi-line text area.
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    for name in ["Sales by Region", "Monthly Summary", "Customer List"] {
        list.append(&gtk::Label::builder().label(name).xalign(0.0).margin_top(4).margin_bottom(4).margin_start(6).build());
    }
    list.select_row(list.row_at_index(1).as_ref());
    let list_frame = gtk::Frame::new(None);
    list_frame.set_child(Some(&list));
    body.append(&list_frame);

    let text = gtk::TextView::new();
    text.buffer().set_text("SELECT region, SUM(amount)\nFROM sales\nGROUP BY region;");
    text.set_top_margin(4);
    text.set_left_margin(6);
    let scrolled = gtk::ScrolledWindow::builder().min_content_height(72).child(&text).build();
    scrolled.add_css_class("frame");
    body.append(&scrolled);

    group.add(&body);
    group
}

/// Builds the Table Layout preferences page.
fn build_table_layout_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let layout = &settings.view.table_layout;
    let page = adw::PreferencesPage::builder().title("Table Layout").icon_name("view-grid-symbolic").build();

    let header = adw::PreferencesGroup::builder().title("Header Style").build();
    header.add(&text_style_row(
        "Custom Header Font",
        "view.table_layout.header.enabled",
        "view.table_layout.header.style",
        &layout.header,
        on_change,
    ));
    page.add(&header);

    let body = adw::PreferencesGroup::builder().title("Body Style").build();
    body.add(&text_style_row(
        "Custom Body Font",
        "view.table_layout.body.enabled",
        "view.table_layout.body.style",
        &layout.body,
        on_change,
    ));
    body.add(&switch_row(
        "Alternate background colors",
        "view.table_layout.alternate_body_background_enabled",
        layout.alternate_body_background_enabled,
        on_change,
    ));
    page.add(&body);

    let minimap = adw::PreferencesGroup::builder().title("Minimap").build();
    minimap.add(&minimap_mode_row(layout.minimap_mode, on_change));
    let (diff_row, sensitivity_row) =
        minimap_diff_rows(layout.minimap_show_diff, layout.minimap_diff_sensitivity, on_change);
    minimap.add(&diff_row);
    minimap.add(&sensitivity_row);
    page.add(&minimap);
    page
}

/// Builds the Desktop Integration preferences page.
fn build_desktop_integration_page(
    settings: &AppSettings,
    on_install_desktop_integration: Rc<dyn Fn()>,
    on_set_default_desktop_application: Rc<dyn Fn()>,
) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder().title("Desktop Integration").icon_name("computer-symbolic").build();
    let group = adw::PreferencesGroup::builder()
        .title("AppImage Desktop Integration")
        .description(gtk::glib::markup_escape_text(&integration_status_text(settings)))
        .build();

    let install = adw::ActionRow::builder().title("Install desktop integration").build();
    let install_button = gtk::Button::with_label("Install");
    install_button.set_valign(gtk::Align::Center);
    install_button.connect_clicked(move |_| on_install_desktop_integration());
    install.add_suffix(&install_button);
    group.add(&install);

    if has_desktop_integration(settings) {
        let default_row = adw::ActionRow::builder().title("Make default app for .akh files").build();
        let default_button = gtk::Button::with_label("Make Default");
        default_button.set_valign(gtk::Align::Center);
        default_button.connect_clicked(move |_| on_set_default_desktop_application());
        default_row.add_suffix(&default_button);
        group.add(&default_row);
    }
    page.add(&group);
    page
}

/// Builds one text-entry preference row.
fn text_entry_row(title: &str, value: &str, key: &'static str, on_change: &OnChange) -> adw::EntryRow {
    let row = adw::EntryRow::builder().title(title).build();
    row.set_text(value);
    let on_change = on_change.clone();
    row.connect_changed(move |row| {
        on_change(key.to_string(), PreferenceValue::String(row.text().to_string()));
    });
    row
}

/// Builds one boolean preference row.
fn switch_row(title: &str, key: &'static str, active: bool, on_change: &OnChange) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title(title).active(active).build();
    let on_change = on_change.clone();
    row.connect_active_notify(move |row| {
        on_change(key.to_string(), PreferenceValue::Bool(row.is_active()));
    });
    row
}

/// Builds an expandable row with an enable switch whose body holds the font and color controls.
fn text_style_row(
    title: &str,
    enabled_key: &'static str,
    style_key: &'static str,
    preference: &TableTextStylePreference,
    on_change: &OnChange,
) -> adw::ExpanderRow {
    let row = adw::ExpanderRow::builder()
        .title(title)
        .show_enable_switch(true)
        .enable_expansion(preference.enabled)
        .build();

    let style_state = Rc::new(RefCell::new(preference.style.clone()));
    let mut rows = text_style_rows(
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
                on_change(style_key.to_string(), PreferenceValue::TextStyle(style.clone()));
            }
        },
    );

    let background_row = color_row("Background color", preference.style.background_color.clone(), {
        let style_state = style_state.clone();
        let on_change = on_change.clone();
        move |color| {
            style_state.borrow_mut().background_color = color;
            on_change(
                style_key.to_string(),
                PreferenceValue::TextStyle(style_state.borrow().clone()),
            );
        }
    });
    rows.push(card_row(&background_row).upcast());
    for body_row in &rows {
        body_row.set_sensitive(preference.enabled);
        row.add_row(body_row);
    }

    let on_change = on_change.clone();
    row.connect_enable_expansion_notify(move |row| {
        // The saved style is kept while disabled, so turning the switch back on restores it.
        for body_row in &rows {
            body_row.set_sensitive(row.enables_expansion());
        }
        on_change(enabled_key.to_string(), PreferenceValue::Bool(row.enables_expansion()));
    });
    row
}

/// Builds one color selector row.
fn color_row(label: &str, current: String, on_change: impl Fn(String) + 'static) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_hexpand(true);

    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    row.append(&label);

    let button = crate::ui::workspace::page_layout::common::color::new_color_button(false);
    button.set_rgba(&rgba_from_hex(&current));
    button.connect_rgba_notify(move |button| {
        on_change(hex_from_rgba(&button.rgba()));
    });
    row.append(&button);
    row
}

/// Builds the minimap type row.
fn minimap_mode_row(current: TableMinimapMode, on_change: &OnChange) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title("Type")
        .model(&gtk::StringList::new(&["Simplified", "True layout"]))
        .build();
    row.set_selected(match current {
        TableMinimapMode::Simplified => 0,
        TableMinimapMode::TrueLayout => 1,
    });
    let on_change = on_change.clone();
    row.connect_selected_notify(move |row| {
        let value = if row.selected() == 1 { TableMinimapMode::TrueLayout } else { TableMinimapMode::Simplified };
        on_change(
            String::from("view.table_layout.minimap_mode"),
            PreferenceValue::TableMinimapMode(value),
        );
    });
    row
}

/// Builds the minimap diff overlay switch and the sensitivity row that follows it.
fn minimap_diff_rows(show_diff: bool, sensitivity: f64, on_change: &OnChange) -> (adw::SwitchRow, adw::ActionRow) {
    let diff_row = adw::SwitchRow::builder()
        .title("Show Diff")
        .subtitle("Highlight bands where the rows change")
        .active(show_diff)
        .build();

    let sensitivity_row = adw::ActionRow::builder().title("Sensitivity").build();
    let scale = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        MINIMAP_DIFF_SENSITIVITY_MIN,
        MINIMAP_DIFF_SENSITIVITY_MAX,
        0.01,
    );
    scale.set_width_request(220);
    scale.set_valign(gtk::Align::Center);
    scale.set_draw_value(false);
    scale.set_value(sensitivity.clamp(MINIMAP_DIFF_SENSITIVITY_MIN, MINIMAP_DIFF_SENSITIVITY_MAX));
    sensitivity_row.add_suffix(&scale);
    sensitivity_row.set_sensitive(show_diff);

    diff_row.connect_active_notify({
        let (sensitivity_row, on_change) = (sensitivity_row.clone(), on_change.clone());
        move |row| {
            // The sensitivity is still saved while disabled, so turning diffs back on restores
            // the user's previous threshold; only the row's sensitivity changes.
            sensitivity_row.set_sensitive(row.is_active());
            on_change(String::from("view.table_layout.minimap_show_diff"), PreferenceValue::Bool(row.is_active()));
        }
    });
    let on_change = on_change.clone();
    scale.connect_value_changed(move |scale| {
        on_change(
            String::from("view.table_layout.minimap_diff_sensitivity"),
            PreferenceValue::Float(
                scale.value().clamp(MINIMAP_DIFF_SENSITIVITY_MIN, MINIMAP_DIFF_SENSITIVITY_MAX),
            ),
        );
    });
    (diff_row, sensitivity_row)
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

/// Adds scheduler settings using the same searchable Adwaita rows as other preferences.
fn build_scheduler_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Scheduler")
        .icon_name("appointment-soon-symbolic")
        .build();
    let group=adw::PreferencesGroup::builder().title("Scheduled Reports").build();
    group.add(&switch_row("Enable scheduler","scheduler.enabled",settings.scheduler.enabled,on_change));
    let row=adw::ActionRow::builder().title("Enable system tray icon").build();
    let controls=gtk::Box::new(gtk::Orientation::Horizontal,10);controls.set_valign(gtk::Align::Center);
    let warning=gtk::Image::from_icon_name("dialog-warning-symbolic");warning.add_css_class("error");warning.set_visible(false);
    let toggle=gtk::Switch::builder().active(settings.scheduler.tray_enabled).valign(gtk::Align::Center).build();
    controls.append(&warning);controls.append(&toggle);row.add_suffix(&controls);row.set_activatable_widget(Some(&toggle));
    update_tray_warning(&warning,toggle.is_active());
    toggle.connect_active_notify({let warning=warning.clone();let on_change=on_change.clone();move |toggle|{on_change("scheduler.tray_enabled".into(),PreferenceValue::Bool(toggle.is_active()));update_tray_warning(&warning,toggle.is_active());}});
    // A tray host may appear/disappear while preferences stays open (for
    // example when the user enables a desktop extension).
    gtk::glib::timeout_add_seconds_local(5,{let warning=warning.downgrade();let toggle=toggle.downgrade();move ||{let (Some(warning),Some(toggle))=(warning.upgrade(),toggle.upgrade()) else{return gtk::glib::ControlFlow::Break};update_tray_warning(&warning,toggle.is_active());gtk::glib::ControlFlow::Continue}});
    group.add(&row);
    group.add(&switch_row("Start Akhsia at login","scheduler.start_at_login",settings.scheduler.start_at_login,on_change));
    page.add(&group);
    page
}
/// Keeps the independently configurable lifecycle notifications enabled by default.
fn build_notifications_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Notifications")
        .icon_name("preferences-system-notifications-symbolic")
        .build();
    let group = adw::PreferencesGroup::builder()
        .title("Scheduled Job Notifications")
        .build();
    for (title, key, value) in [
        (
            "When a scheduled job starts",
            "notifications.job_started",
            settings.notifications.job_started,
        ),
        (
            "When a scheduled job completes",
            "notifications.job_completed",
            settings.notifications.job_completed,
        ),
        (
            "When a scheduled job fails",
            "notifications.job_failed",
            settings.notifications.job_failed,
        ),
    ] {
        group.add(&switch_row(title, key, value, on_change));
    }
    page.add(&group);
    page
}

/// Warns only for an enabled tray preference, using the same host check as tray creation.
fn update_tray_warning(icon:&gtk::Image,enabled:bool){
    let error=enabled.then(crate::system_tray::support_error).flatten();
    icon.set_tooltip_text(error.as_deref());icon.set_visible(error.is_some());
}
