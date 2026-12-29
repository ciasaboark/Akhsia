//! The AI Assistant section of Preferences.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use akhsia_ai::connection::{Connection, ConnectionKind};
use akhsia_ai::tools::{Area, Registry, ToolSpec};
use relm4::gtk;
use relm4::gtk::glib;

use crate::application_database::assistant::{AssistantPreferences, StoredConnection};
use crate::assistant::service::AssistantService;
use crate::assistant::status::{Indicator, indicator, label, usage_summary};

/// The parts of the page that are rebuilt as the setup changes.
struct Parts {
    configured: adw::PreferencesGroup,
    available: adw::PreferencesGroup,
    preferred_connection: adw::ComboRow,
    preferred_model: adw::ComboRow,
    rows: RefCell<Vec<(adw::PreferencesGroup, gtk::Widget)>>,
    /// The connections and models listed in the two combo boxes, after their first entry.
    connection_ids: RefCell<Vec<String>>,
    model_ids: RefCell<Vec<String>>,
    refreshing: Cell<bool>,
}

fn light(indicator: Indicator) -> gtk::Box {
    let class = match indicator {
        Indicator::Unknown => "unknown",
        Indicator::Good => "good",
        Indicator::Warning => "warning",
        Indicator::Problem => "problem",
    };
    gtk::Box::builder().css_classes(["ai-light", class]).valign(gtk::Align::Center).build()
}

fn connection_row(service: &AssistantService, stored: &StoredConnection) -> adw::ActionRow {
    let connection = &stored.connection;
    let status = service.status(&connection.id);
    let used = service.last_known_usage(&connection.id);
    let mut lines: Vec<String> = connection.account.iter().cloned().collect();
    lines.push(usage_summary(&connection.limits, used));
    let row = adw::ActionRow::builder().title(connection.title()).subtitle(lines.join("\n")).use_markup(false).build();
    row.add_prefix(&light(indicator(&status, &connection.limits, used)));
    let pill = gtk::Label::builder().label(label(&status, &connection.limits, used)).css_classes(["ai-pill"]).valign(gtk::Align::Center).build();
    if let crate::assistant::status::Status::Problem { message, .. } = &status {
        pill.set_tooltip_text(Some(message));
    }
    row.add_suffix(&pill);
    let gear = gtk::Button::builder()
        .icon_name("emblem-system-symbolic")
        .tooltip_text(format!("Configure {}", connection.title()))
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    gear.connect_clicked({
        let (service, connection) = (service.clone(), connection.clone());
        move |button| {
            // The connection as it is now, in case it changed since the row was made.
            let current = service.connection(&connection.id).map_or_else(|| connection.clone(), |stored| stored.connection);
            super::connection_window::show(window_of(button).as_ref(), &service, current, false);
        }
    });
    row.add_suffix(&gear);
    row.set_activatable_widget(Some(&gear));
    row
}

fn window_of(widget: &impl IsA<gtk::Widget>) -> Option<gtk::Window> {
    widget.root().and_downcast::<gtk::Window>()
}

/// The kinds that can still be added.
fn available_kinds(connections: &[StoredConnection]) -> Vec<ConnectionKind> {
    ConnectionKind::ALL
        .into_iter()
        .filter(|kind| kind.allows_several() || !connections.iter().any(|stored| stored.connection.kind == *kind))
        .collect()
}

fn available_row(service: &AssistantService, kind: ConnectionKind) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(kind.offered_title()).subtitle(kind.description()).use_markup(false).build();
    let add = gtk::Button::builder()
        .label(if kind.allows_several() { "Add Connection" } else { "Set Up Now" })
        .valign(gtk::Align::Center)
        .build();
    add.connect_clicked({
        let service = service.clone();
        move |button| {
            let connection = Connection::new(uuid::Uuid::new_v4().to_string(), kind, "");
            super::connection_window::show(window_of(button).as_ref(), &service, connection, true);
        }
    });
    row.add_suffix(&add);
    row
}

fn string_list(first: &str, rest: &[String]) -> gtk::StringList {
    let mut names = vec![first];
    names.extend(rest.iter().map(String::as_str));
    gtk::StringList::new(&names)
}

fn position(ids: &[String], chosen: Option<&String>) -> u32 {
    chosen.and_then(|chosen| ids.iter().position(|id| id == chosen)).map_or(0, |index| u32::try_from(index + 1).unwrap_or(0))
}

fn refresh(service: &AssistantService, parts: &Parts) {
    parts.refreshing.set(true);
    for (group, row) in parts.rows.borrow_mut().drain(..) {
        group.remove(&row);
    }
    let connections = service.connections();
    let add = |group: &adw::PreferencesGroup, row: adw::ActionRow| {
        group.add(&row);
        parts.rows.borrow_mut().push((group.clone(), row.upcast()));
    };
    if connections.is_empty() {
        add(&parts.configured, adw::ActionRow::builder().title("No providers are set up yet").build());
    }
    for stored in &connections {
        add(&parts.configured, connection_row(service, stored));
    }
    for kind in available_kinds(&connections) {
        add(&parts.available, available_row(service, kind));
    }

    let preferences = service.preferences();
    let ids: Vec<String> = connections.iter().map(|stored| stored.connection.id.clone()).collect();
    let titles: Vec<String> = connections.iter().map(|stored| stored.connection.title()).collect();
    parts.preferred_connection.set_model(Some(&string_list("No preference", &titles)));
    parts.preferred_connection.set_selected(position(&ids, preferences.preferred_connection.as_ref()));
    let models: Vec<String> = connections
        .iter()
        .find(|stored| Some(&stored.connection.id) == preferences.preferred_connection.as_ref())
        .map(|stored| stored.models.iter().map(|model| model.id.clone()).collect())
        .unwrap_or_default();
    parts.preferred_model.set_model(Some(&string_list("The connection's default", &models)));
    parts.preferred_model.set_selected(position(&models, preferences.preferred_model.as_ref()));
    parts.preferred_model.set_sensitive(!models.is_empty());
    *parts.connection_ids.borrow_mut() = ids;
    *parts.model_ids.borrow_mut() = models;
    parts.refreshing.set(false);
}

fn save(service: &AssistantService, change: impl FnOnce(&mut AssistantPreferences) + 'static) {
    // Saving rebuilds parts of the page, which waits until the widget has finished reporting.
    let service = service.clone();
    glib::idle_add_local_once(move || {
        if let Err(error) = service.update_preferences(change) {
            log::warn!("The assistant's preferences could not be saved: {error}");
        }
    });
}

fn limit_row(title: &str, subtitle: &str, value: u32) -> adw::SpinRow {
    let row = adw::SpinRow::with_range(1.0, 500.0, 1.0);
    row.set_title(title);
    row.set_subtitle(subtitle);
    row.set_value(f64::from(value));
    row
}

/// Lets the controls of `group` be used only while the assistant is switched on.
fn only_while_on(enabled: &adw::SwitchRow, group: &adw::PreferencesGroup) {
    enabled.bind_property("active", group, "sensitive").sync_create().build();
}

/// One group of switches for each part of the app the tools work on.
fn tool_groups(service: &AssistantService, registry: &Registry) -> Vec<adw::PreferencesGroup> {
    let switches = service.preferences().tools;
    let mut groups: Vec<(Area, adw::PreferencesGroup)> = Vec::new();
    for spec in registry.specs() {
        if groups.last().is_none_or(|(area, _)| *area != spec.area) {
            let title = format!("Tools: {}", spec.area.title());
            let group = adw::PreferencesGroup::builder().title(gtk::glib::markup_escape_text(&title)).build();
            if groups.is_empty() {
                group.set_description(Some("What the assistant may do. Anything that needs approval asks you first."));
            }
            groups.push((spec.area, group));
        }
        if let Some((_, group)) = groups.last() {
            group.add(&tool_row(service, spec, switches.is_enabled(spec)));
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

fn tool_row(service: &AssistantService, spec: &ToolSpec, on: bool) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title(spec.name).subtitle(spec.summary).use_markup(false).active(on).build();
    let tags = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    tags.set_valign(gtk::Align::Center);
    let mut names = vec![spec.access.label()];
    if spec.gated {
        names.push("Asks first");
    }
    if spec.reads_data {
        names.push("Sees data");
    }
    for name in names {
        tags.append(&gtk::Label::builder().label(name).css_classes(["ai-pill"]).build());
    }
    row.add_suffix(&tags);
    row.connect_active_notify({
        let (service, name) = (service.clone(), spec.name);
        move |row| {
            let on = row.is_active();
            save(&service, move |preferences| {
                preferences.tools.0.insert(name.to_owned(), on);
            });
        }
    });
    row
}

pub(crate) fn build(service: &AssistantService) -> adw::PreferencesPage {
    super::style::install();
    let preferences = service.preferences();
    let page = adw::PreferencesPage::builder().title("AI Assistant").icon_name("chat-message-new-symbolic").build();

    let general = adw::PreferencesGroup::builder().title("Privacy").description(super::PRIVACY_FULL).build();
    let enabled = adw::SwitchRow::builder().title("Enable AI assistant").active(preferences.enabled).build();
    enabled.connect_active_notify({
        let service = service.clone();
        move |row| {
            let on = row.is_active();
            save(&service, move |preferences| preferences.enabled = on);
            if on {
                let service = service.clone();
                // After the preference is saved.
                glib::idle_add_local_once(move || service.check_all());
            }
        }
    });
    general.add(&enabled);
    page.add(&general);

    let parts = Rc::new(Parts {
        configured: adw::PreferencesGroup::builder().title("Your Providers").build(),
        available: adw::PreferencesGroup::builder().title("Add a Provider").build(),
        preferred_connection: adw::ComboRow::builder().title("Provider").build(),
        preferred_model: adw::ComboRow::builder().title("Model").build(),
        rows: RefCell::new(Vec::new()),
        connection_ids: RefCell::new(Vec::new()),
        model_ids: RefCell::new(Vec::new()),
        refreshing: Cell::new(false),
    });
    only_while_on(&enabled, &parts.configured);
    only_while_on(&enabled, &parts.available);
    page.add(&parts.configured);
    page.add(&parts.available);
    let preferred = adw::PreferencesGroup::builder()
        .title("Preferred Provider")
        .description("Used when Akhsia starts. Otherwise the last one used is chosen.")
        .build();
    preferred.add(&parts.preferred_connection);
    preferred.add(&parts.preferred_model);
    only_while_on(&enabled, &preferred);
    page.add(&preferred);

    let approvals = adw::PreferencesGroup::builder().title("Approvals").build();
    let remember = adw::SwitchRow::builder()
        .title("Offer to remember approvals")
        .subtitle("A request can let similar changes through for a few minutes. Reading connections, deleting connections, templates or jobs and other risky actions always ask.")
        .active(preferences.remember_approvals)
        .build();
    remember.connect_active_notify({
        let service = service.clone();
        move |row| {
            let on = row.is_active();
            // At once, so that switching it off closes the open gates without delay.
            if let Err(error) = service.update_preferences(|preferences| preferences.remember_approvals = on) {
                log::warn!("The assistant's preferences could not be saved: {error}");
            }
        }
    });
    approvals.add(&remember);
    only_while_on(&enabled, &approvals);
    page.add(&approvals);

    let chat = adw::PreferencesGroup::builder().title("Chat").build();
    let timestamps = adw::SwitchRow::builder().title("Show timestamps").subtitle("When each message was written").active(preferences.show_timestamps).build();
    timestamps.connect_active_notify({
        let service = service.clone();
        move |row| {
            let on = row.is_active();
            save(&service, move |preferences| preferences.show_timestamps = on);
        }
    });
    let durations = adw::SwitchRow::builder()
        .title("Show durations")
        .subtitle("How long each response and tool took, and the turn as a whole")
        .active(preferences.show_durations)
        .build();
    durations.connect_active_notify({
        let service = service.clone();
        move |row| {
            let on = row.is_active();
            save(&service, move |preferences| preferences.show_durations = on);
        }
    });
    chat.add(&timestamps);
    chat.add(&durations);
    only_while_on(&enabled, &chat);
    page.add(&chat);

    let limits = adw::PreferencesGroup::builder()
        .title("Limits")
        .description("At a limit the assistant stops and asks whether to continue.")
        .build();
    let per_turn = limit_row("Tool calls for each message", "All tools together", preferences.calls.per_turn);
    let per_tool = limit_row("Calls of one tool for each message", "Stops a tool being called over and over", preferences.calls.per_tool);
    per_turn.connect_value_notify({
        let service = service.clone();
        move |row| {
            let value = row.value() as u32;
            save(&service, move |preferences| preferences.calls.per_turn = value);
        }
    });
    per_tool.connect_value_notify({
        let service = service.clone();
        move |row| {
            let value = row.value() as u32;
            save(&service, move |preferences| preferences.calls.per_tool = value);
        }
    });
    limits.add(&per_turn);
    limits.add(&per_tool);
    only_while_on(&enabled, &limits);
    page.add(&limits);

    for group in tool_groups(service, &crate::assistant::tools::catalog().registry) {
        only_while_on(&enabled, &group);
        page.add(&group);
    }

    let records = adw::PreferencesGroup::builder()
        .title("Audit Log")
        .description("What you and the assistant said, and what it did, is kept on this computer for three months. Thinking is not kept, and the log is not encrypted.")
        .build();
    let log = adw::ActionRow::builder().title("Records").build();
    let view = gtk::Button::builder().label("View Log").valign(gtk::Align::Center).build();
    view.connect_clicked({
        let service = service.clone();
        move |button| super::audit_window::show(window_of(button).as_ref(), &service)
    });
    let clear = gtk::Button::builder().label("Clear Log").valign(gtk::Align::Center).css_classes(["destructive-action"]).build();
    clear.connect_clicked({
        let service = service.clone();
        move |button| super::audit_window::clear_after_asking(window_of(button).as_ref(), &service, || {})
    });
    log.add_suffix(&view);
    log.add_suffix(&clear);
    records.add(&log);
    only_while_on(&enabled, &records);
    page.add(&records);

    parts.preferred_connection.connect_selected_notify({
        let (service, parts) = (service.clone(), Rc::downgrade(&parts));
        move |row| {
            let Some(parts) = parts.upgrade().filter(|parts| !parts.refreshing.get()) else { return };
            let chosen = (row.selected() as usize).checked_sub(1).and_then(|index| parts.connection_ids.borrow().get(index).cloned());
            save(&service, move |preferences| {
                preferences.preferred_connection = chosen;
                preferences.preferred_model = None;
            });
        }
    });
    parts.preferred_model.connect_selected_notify({
        let (service, parts) = (service.clone(), Rc::downgrade(&parts));
        move |row| {
            let Some(parts) = parts.upgrade().filter(|parts| !parts.refreshing.get()) else { return };
            let chosen = (row.selected() as usize).checked_sub(1).and_then(|index| parts.model_ids.borrow().get(index).cloned());
            save(&service, move |preferences| preferences.preferred_model = chosen);
        }
    });

    refresh(service, &parts);
    service.refresh_usage();
    // Rebuilt once after any number of changes, and only while the page exists.
    let pending = Rc::new(Cell::new(false));
    let listener: Rc<dyn Fn()> = {
        let (service, parts) = (service.clone(), parts.clone());
        Rc::new(move || {
            if pending.replace(true) {
                return;
            }
            let (service, parts, pending) = (service.clone(), parts.clone(), pending.clone());
            glib::idle_add_local_once(move || {
                pending.set(false);
                refresh(&service, &parts);
            });
        })
    };
    service.listen(&listener);
    page.connect_map(move |_| {
        // The page keeps its listener alive.
        let _ = &listener;
    });
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_kinds_that_allow_several_stay_on_offer_once_set_up() {
        let stored = |kind| StoredConnection { connection: Connection::new("a", kind, "x"), models: Vec::new() };
        assert_eq!(available_kinds(&[]).len(), 6);
        let left = available_kinds(&[stored(ConnectionKind::Claude), stored(ConnectionKind::Ollama)]);
        assert_eq!(left, vec![ConnectionKind::OpenAiApiKey, ConnectionKind::OpenAiSignIn, ConnectionKind::Ollama, ConnectionKind::OpenAiCompatible, ConnectionKind::AzureOpenAi]);
    }
}
