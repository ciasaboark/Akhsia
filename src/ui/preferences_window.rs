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
    dialog.add(&build_formats_page(&settings.formats, on_change.clone()));
    dialog.add(&build_scheduler_page(&settings, &on_change));
    dialog.add(&build_notifications_page(&settings, &on_change));
    dialog.add(&build_analytics_page(&settings, &on_change));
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

/// Builds the Analytics page: what may be sent to the developers, which is nothing until the user allows it.
fn build_analytics_page(settings: &AppSettings, on_change: &OnChange) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Analytics")
        .icon_name("preferences-system-privacy-symbolic")
        .build();
    let group = adw::PreferencesGroup::builder()
        .title("Analytics")
        .description(
            "When Akhsia crashes or hits an unexpected error, a report can be sent to the developers so that it can be \
             fixed. A report has the version, the operating system and where in the program it happened. Your name, \
             the name of this computer and the folders under your home folder are taken out first. Reports, queries, \
             connections and files are never sent. Nothing is sent unless this is turned on.",
        )
        .build();
    group.add(&switch_row("Send analytics", "analytics.enabled", settings.analytics.enabled, on_change));
    group.add(&analytics_id_row(&settings.analytics.tracking_id, on_change));
    page.add(&group);
    page
}

/// Builds the row that shows the analytics ID and has the button that makes a new one.
fn analytics_id_row(tracking_id: &str, on_change: &OnChange) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title("Analytics ID")
        .subtitle(tracking_id)
        .subtitle_selectable(true)
        .build();
    row.add_css_class("property");
    let button = gtk::Button::builder().label("Generate new Analytics ID").valign(gtk::Align::Center).build();
    button.set_tooltip_text(Some("Reports sent before cannot be linked to the new ID"));
    {
        let (row, on_change) = (row.clone(), on_change.clone());
        button.connect_clicked(move |button| {
            let parent = button.root().and_then(|root| root.downcast::<gtk::Window>().ok());
            let (row, on_change) = (row.clone(), on_change.clone());
            let dialog = crate::ui::confirmation_dialog::build_confirmation(
                parent.as_ref(),
                "Generate a new Analytics ID?",
                "Reports sent from now on cannot be linked to the ones sent with the old ID.",
                "Generate",
                false,
                move || use_new_analytics_id(&row, &on_change),
                || {},
            );
            dialog.window.present();
        });
    }
    row.add_suffix(&button);
    row
}

/// Makes a new analytics ID, shows it and passes it on.
fn use_new_analytics_id(row: &adw::ActionRow, on_change: &OnChange) {
    let id = crate::app_settings::AnalyticsSettings::new_tracking_id();
    row.set_subtitle(&id);
    on_change("analytics.tracking_id".to_string(), PreferenceValue::String(id));
}

/// Warns only for an enabled tray preference, using the same host check as tray creation.
fn update_tray_warning(icon:&gtk::Image,enabled:bool){
    let error=enabled.then(crate::system_tray::support_error).flatten();
    icon.set_tooltip_text(error.as_deref());icon.set_visible(error.is_some());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Finds the first switch row below a widget.
    fn first_switch(widget: &gtk::Widget) -> Option<adw::SwitchRow> {
        if let Ok(row) = widget.clone().downcast::<adw::SwitchRow>() {
            return Some(row);
        }
        let mut child = widget.first_child();
        while let Some(next) = child {
            if let Some(found) = first_switch(&next) {
                return Some(found);
            }
            child = next.next_sibling();
        }
        None
    }

    #[gtk::test]
    fn analytics_start_off_and_turning_them_on_is_passed_on() {
        let asked: Rc<RefCell<Vec<(String, PreferenceValue)>>> = Rc::default();
        let on_change: OnChange = {
            let asked = asked.clone();
            Rc::new(move |key, value| asked.borrow_mut().push((key, value)))
        };
        let page = build_analytics_page(&AppSettings::default(), &on_change);
        let row = first_switch(page.upcast_ref()).expect("a switch");
        assert_eq!(row.title(), "Send analytics");
        assert!(!row.is_active(), "nothing is sent until the user says so");
        row.set_active(true);
        assert_eq!(*asked.borrow(), vec![("analytics.enabled".to_string(), PreferenceValue::Bool(true))]);
        let mut allowed = AppSettings::default();
        allowed.analytics.enabled = true;
        let page = build_analytics_page(&allowed, &on_change);
        assert!(first_switch(page.upcast_ref()).expect("a switch").is_active(), "and it shows what was chosen");
    }

    #[gtk::test]
    fn the_analytics_id_is_shown_and_a_new_one_is_shown_and_passed_on() {
        let asked: Rc<RefCell<Vec<(String, PreferenceValue)>>> = Rc::default();
        let on_change: OnChange = {
            let asked = asked.clone();
            Rc::new(move |key, value| asked.borrow_mut().push((key, value)))
        };
        let old = "5b0c9a52-0d5e-4d1e-9a3f-0a7b1c2d3e4f";
        let row = analytics_id_row(old, &on_change);
        assert_eq!(row.title(), "Analytics ID");
        assert_eq!(row.subtitle().as_deref(), Some(old));
        use_new_analytics_id(&row, &on_change);
        let shown = row.subtitle().unwrap().to_string();
        assert_ne!(shown, old);
        assert!(uuid::Uuid::parse_str(&shown).is_ok());
        assert_eq!(*asked.borrow(), vec![("analytics.tracking_id".to_string(), PreferenceValue::String(shown))]);
    }
}
