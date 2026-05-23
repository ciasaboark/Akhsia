use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;
use std::time::Instant;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::query_execution;
use crate::state::{ConnectionProfile, ConnectionSchema, ConnectionSchemaSource, ConnectionType};

/// Maximum time to wait for schema discovery before reporting a timeout.
const SCHEMA_REFRESH_TIMEOUT: Duration = Duration::from_secs(30);

/// Number of enabled schema names shown inline in the connection detail pane.
const DETAIL_SCHEMA_PREVIEW_LIMIT: usize = 3;

/// Owns the reusable schema-management panel embedded in the connection editor.
#[derive(Clone)]
pub(super) struct SchemaManagerPanel {
    /// Root widget containing the schema toolbar, list, and status message.
    pub(super) root: gtk::Box,
    /// Connection profile id represented by this panel.
    profile_id: u64,
    /// Shared schema editing context.
    context: SchemaUiContext,
    /// List container rebuilt as schemas are edited or refreshed.
    list_box: gtk::Box,
    /// Bottom status label used when refresh errors should not replace the list.
    status_label: gtk::Label,
    /// Refresh action button.
    refresh_button: gtk::Button,
    /// Select-all action button.
    select_all_button: gtk::Button,
    /// Select-none action button.
    select_none_button: gtk::Button,
}

/// Tracks whether the schema manager list should show data, loading, or an inline error.
#[derive(Clone, Debug, Default)]
enum SchemaListState {
    /// Shows the saved user and found schemas.
    #[default]
    Ready,
    /// Replaces the list with an indeterminate loading indicator.
    Refreshing,
    /// Shows an error in the Found Schemas section because no found schemas exist.
    EmptyFoundError(String),
}

/// Carries the shared manage-connections state needed by the schema manager.
#[derive(Clone)]
pub(super) struct SchemaUiContext {
    /// Parent manage-connections window used for modal children.
    pub(super) window: gtk::Window,
    /// Mutable list of app connection profiles.
    pub(super) connection_profiles: Rc<RefCell<Vec<ConnectionProfile>>>,
    /// Next available connection id, forwarded for full-pane refreshes.
    pub(super) next_connection_id: Rc<Cell<u64>>,
    /// Callback used to notify the app when connection settings change.
    pub(super) on_changed: Rc<dyn Fn(Vec<ConnectionProfile>)>,
    /// Currently selected connection id.
    pub(super) selected_connection_id: Rc<RefCell<Option<u64>>>,
    /// Left-side connection list container.
    pub(super) list_box: gtk::Box,
    /// Right-side connection detail container.
    pub(super) detail_panel: gtk::Box,
    /// Whether edits should be written to app settings immediately.
    pub(super) persist_immediately: bool,
}

/// Builds the schemas detail section shown in the connection detail pane.
pub(super) fn build_detail_section(profile: &ConnectionProfile) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    root.set_hexpand(true);

    let title = gtk::Label::new(Some("Schemas"));
    title.add_css_class("heading");
    title.set_xalign(0.0);

    root.append(&title);

    let enabled_names = enabled_schema_names(profile);
    let summary = compact_schema_summary(&enabled_names, DETAIL_SCHEMA_PREVIEW_LIMIT);
    let label = gtk::Label::new(Some(&summary));
    label.set_xalign(0.0);
    label.set_wrap(true);
    if enabled_names.is_empty() {
        label.add_css_class("dim-label");
    }
    root.append(&label);

    root
}

/// Returns whether a selected driver is known to support real schemas.
pub(super) fn driver_is_known_schema_capable(driver_name: &str) -> bool {
    if super::sqlite::is_sqlite_driver(driver_name) {
        return false;
    }

    let lower = driver_name.to_ascii_lowercase();
    lower.contains("snowflake")
        || lower.contains("postgres")
        || lower.contains("psqlodbc")
        || lower.contains("sql server")
        || lower.contains("msodbcsql")
        || lower.contains("oracle")
        || lower.contains("db2")
        || lower.contains("ibm data server")
        || lower.contains("redshift")
        || lower.contains("trino")
        || lower.contains("presto")
        || lower.contains("databricks")
        || lower.contains("spark")
        || lower.contains("duckdb")
}

/// Returns enabled schema names with exact duplicate names removed in display order.
fn enabled_schema_names(profile: &ConnectionProfile) -> Vec<String> {
    let mut names = Vec::new();
    for schema in &profile.schemas {
        if !schema.enabled || names.iter().any(|name: &String| name == &schema.name) {
            continue;
        }
        names.push(schema.name.clone());
    }
    names
}

/// Formats enabled schema names into a short single-line summary.
fn compact_schema_summary(names: &[String], preview_limit: usize) -> String {
    if names.is_empty() {
        return "No schemas enabled.".to_string();
    }

    /*
     * The detail pane should stay readable even for Snowflake databases with
     * dozens of schemas enabled. Showing a short prefix keeps the section
     * scannable while still making it clear that more schemas are available.
     */
    let visible_count = names.len().min(preview_limit.max(1));
    let mut summary = names
        .iter()
        .take(visible_count)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let remaining_count = names.len().saturating_sub(visible_count);
    if remaining_count > 0 {
        summary.push_str(&format!(", +{remaining_count} more"));
    }
    summary
}

/// Builds the reusable schema manager panel for a connection profile.
pub(super) fn build_manager_panel(profile_id: u64, context: SchemaUiContext) -> SchemaManagerPanel {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    root.set_margin_top(10);
    root.set_margin_bottom(10);
    root.set_margin_start(10);
    root.set_margin_end(10);
    root.set_hexpand(true);
    root.set_vexpand(true);

    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let title = gtk::Label::new(Some("Schemas"));
    title.add_css_class("title-4");
    title.set_xalign(0.0);
    let toolbar_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    toolbar_spacer.set_hexpand(true);
    let select_all_button =
        super::build_icon_button("checkbox-checked-symbolic", "Select all schemas");
    let select_none_button = super::build_icon_button("checkbox-symbolic", "Select no schemas");
    let refresh_button = super::build_icon_button("view-refresh-symbolic", "Refresh schemas");
    let add_button = super::build_icon_button("list-add-symbolic", "Add schema");
    toolbar.append(&title);
    toolbar.append(&toolbar_spacer);
    toolbar.append(&select_all_button);
    toolbar.append(&select_none_button);
    toolbar.append(&refresh_button);
    toolbar.append(&add_button);

    let status_label = gtk::Label::new(None);
    status_label.set_xalign(0.0);
    status_label.add_css_class("error");

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    let list_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    list_box.set_hexpand(true);
    scroller.set_child(Some(&list_box));

    root.append(&toolbar);
    root.append(&scroller);
    root.append(&status_label);
    rebuild_schema_list(profile_id, &list_box, &context, SchemaListState::Ready);

    {
        let context = context.clone();
        let list_box = list_box.clone();
        select_all_button.connect_clicked(move |_| {
            set_all_schema_entries_enabled(profile_id, true, &context);
            rebuild_schema_list(profile_id, &list_box, &context, SchemaListState::Ready);
            refresh_parent_panes(&context);
        });
    }

    {
        let context = context.clone();
        let list_box = list_box.clone();
        select_none_button.connect_clicked(move |_| {
            set_all_schema_entries_enabled(profile_id, false, &context);
            rebuild_schema_list(profile_id, &list_box, &context, SchemaListState::Ready);
            refresh_parent_panes(&context);
        });
    }

    {
        let context = context.clone();
        let list_box = list_box.clone();
        add_button.connect_clicked(move |_| {
            show_add_schema_dialog(profile_id, context.clone(), list_box.clone());
        });
    }

    {
        let context = context.clone();
        let list_box = list_box.clone();
        let status_label = status_label.clone();
        let refresh_button_for_click = refresh_button.clone();
        let select_all_button_for_click = select_all_button.clone();
        let select_none_button_for_click = select_none_button.clone();
        refresh_button.connect_clicked(move |_| {
            refresh_found_schemas(
                profile_id,
                context.clone(),
                list_box.clone(),
                status_label.clone(),
                refresh_button_for_click.clone(),
                select_all_button_for_click.clone(),
                select_none_button_for_click.clone(),
            );
        });
    }

    SchemaManagerPanel {
        root,
        profile_id,
        context,
        list_box,
        status_label,
        refresh_button,
        select_all_button,
        select_none_button,
    }
}

impl SchemaManagerPanel {
    /// Starts lazy schema discovery when it has not already been attempted.
    pub(super) fn refresh_if_needed(&self) {
        if should_auto_fetch_schemas(self.profile_id, &self.context) {
            self.refresh();
        }
    }

    /// Starts schema discovery immediately.
    pub(super) fn refresh(&self) {
        refresh_found_schemas(
            self.profile_id,
            self.context.clone(),
            self.list_box.clone(),
            self.status_label.clone(),
            self.refresh_button.clone(),
            self.select_all_button.clone(),
            self.select_none_button.clone(),
        );
    }

    /// Rebuilds the schema rows from the current profile state.
    pub(super) fn rebuild(&self) {
        rebuild_schema_list(
            self.profile_id,
            &self.list_box,
            &self.context,
            SchemaListState::Ready,
        );
    }
}

/// Returns whether opening the manager should start the first schema discovery run.
fn should_auto_fetch_schemas(profile_id: u64, context: &SchemaUiContext) -> bool {
    context
        .connection_profiles
        .borrow()
        .iter()
        .find(|profile| profile.id == profile_id)
        .is_some_and(|profile| !profile.schemas_fetched)
}

/// Rebuilds the manager list from the current profile schema entries.
fn rebuild_schema_list(
    profile_id: u64,
    list_box: &gtk::Box,
    context: &SchemaUiContext,
    state: SchemaListState,
) {
    super::clear_children(list_box);

    if matches!(state, SchemaListState::Refreshing) {
        append_loading_state(list_box);
        return;
    }

    let Some(profile) = context
        .connection_profiles
        .borrow()
        .iter()
        .find(|profile| profile.id == profile_id)
        .cloned()
    else {
        return;
    };

    append_schema_group(
        "User Schemas",
        profile
            .schemas
            .iter()
            .enumerate()
            .filter(|(_, schema)| schema.source == ConnectionSchemaSource::User)
            .collect(),
        true,
        None,
        profile_id,
        list_box,
        context,
    );

    append_schema_group(
        "Found Schemas",
        profile
            .schemas
            .iter()
            .enumerate()
            .filter(|(_, schema)| schema.source == ConnectionSchemaSource::Found)
            .collect(),
        false,
        match state {
            SchemaListState::EmptyFoundError(error) => Some(error),
            _ => None,
        },
        profile_id,
        list_box,
        context,
    );
}

/// Appends one schema source group to the manager list.
fn append_schema_group(
    title: &str,
    entries: Vec<(usize, &ConnectionSchema)>,
    allow_delete: bool,
    empty_error: Option<String>,
    profile_id: u64,
    list_box: &gtk::Box,
    context: &SchemaUiContext,
) {
    let label = gtk::Label::new(Some(title));
    label.add_css_class("heading");
    label.set_xalign(0.0);
    list_box.append(&label);

    if entries.is_empty() {
        let empty_text = if let Some(error) = empty_error.as_ref() {
            format!("Error fetching schemas: {error}")
        } else if allow_delete {
            String::from("No user schemas added")
        } else {
            String::from("No schemas found")
        };
        let empty = gtk::Label::new(Some(&empty_text));
        if empty_error.is_some() {
            empty.add_css_class("error");
        } else {
            empty.add_css_class("dim-label");
        }
        empty.set_xalign(0.0);
        empty.set_margin_start(24);
        list_box.append(&empty);
        return;
    }

    for (schema_index, schema) in entries {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_hexpand(true);
        let checkbox = gtk::CheckButton::with_label(&schema.name);
        checkbox.set_active(schema.enabled);
        checkbox.set_hexpand(true);
        checkbox.set_halign(gtk::Align::Fill);
        row.append(&checkbox);

        {
            let context = context.clone();
            checkbox.connect_toggled(move |checkbox| {
                set_schema_entry_enabled(profile_id, schema_index, checkbox.is_active(), &context);
                refresh_parent_panes(&context);
            });
        }

        if allow_delete {
            let delete_button = super::build_icon_button("user-trash-symbolic", "Delete schema");
            delete_button.add_css_class("destructive-action");
            row.append(&delete_button);

            {
                let context = context.clone();
                let list_box = list_box.clone();
                delete_button.connect_clicked(move |_| {
                    delete_schema_entry(profile_id, schema_index, &context);
                    rebuild_schema_list(profile_id, &list_box, &context, SchemaListState::Ready);
                    refresh_parent_panes(&context);
                });
            }
        }

        list_box.append(&row);
    }
}

/// Appends the refresh-in-progress view that replaces the schema list.
fn append_loading_state(list_box: &gtk::Box) {
    let loading_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    loading_box.set_hexpand(true);
    loading_box.set_vexpand(true);
    loading_box.set_halign(gtk::Align::Center);
    loading_box.set_valign(gtk::Align::Center);

    let spinner = gtk::Spinner::new();
    spinner.set_spinning(true);
    let label = gtk::Label::new(Some("Refreshing schemas..."));
    label.add_css_class("dim-label");

    loading_box.append(&spinner);
    loading_box.append(&label);
    list_box.append(&loading_box);
}

/// Shows a small dialog for manually adding a schema name.
fn show_add_schema_dialog(profile_id: u64, context: SchemaUiContext, list_box: gtk::Box) {
    let dialog = gtk::Window::builder()
        .application(&relm4::main_application())
        .title("Add Schema")
        .default_width(420)
        .default_height(160)
        .modal(true)
        .transient_for(&context.window)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);
    let label = gtk::Label::new(Some("Schema Name"));
    label.set_xalign(0.0);
    let entry = gtk::Entry::new();
    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let cancel_button = gtk::Button::with_label("Cancel");
    let add_button = gtk::Button::with_label("Add Schema");
    add_button.add_css_class("suggested-action");
    add_button.set_sensitive(false);
    footer.append(&cancel_button);
    footer.append(&add_button);

    root.append(&label);
    root.append(&entry);
    root.append(&spacer);
    root.append(&footer);
    dialog.set_child(Some(&root));
    super::install_escape_to_close(&dialog);

    {
        let add_button = add_button.clone();
        entry.connect_changed(move |entry| {
            add_button.set_sensitive(!entry.text().trim().is_empty());
        });
    }

    {
        let dialog = dialog.clone();
        cancel_button.connect_clicked(move |_| dialog.close());
    }

    {
        let dialog = dialog.clone();
        let entry = entry.clone();
        let context = context.clone();
        add_button.connect_clicked(move |_| {
            let name = entry.text().trim().to_string();
            if name.is_empty() {
                return;
            }

            add_user_schema(profile_id, name, &context);
            rebuild_schema_list(profile_id, &list_box, &context, SchemaListState::Ready);
            refresh_parent_panes(&context);
            dialog.close();
        });
    }

    dialog.present();
    entry.grab_focus();
}

/// Adds a manually entered schema with enabled=true.
fn add_user_schema(profile_id: u64, name: String, context: &SchemaUiContext) {
    if let Some(profile) = context
        .connection_profiles
        .borrow_mut()
        .iter_mut()
        .find(|profile| profile.id == profile_id)
    {
        profile.schemas.push(ConnectionSchema {
            name,
            enabled: true,
            source: ConnectionSchemaSource::User,
        });
    }
    persist_and_notify(context);
}

/// Removes a schema entry by its current profile-local index.
fn delete_schema_entry(profile_id: u64, schema_index: usize, context: &SchemaUiContext) {
    if let Some(profile) = context
        .connection_profiles
        .borrow_mut()
        .iter_mut()
        .find(|profile| profile.id == profile_id)
        && schema_index < profile.schemas.len()
        && profile.schemas[schema_index].source == ConnectionSchemaSource::User
    {
        profile.schemas.remove(schema_index);
    }
    persist_and_notify(context);
}

/// Updates one schema checkbox state.
fn set_schema_entry_enabled(
    profile_id: u64,
    schema_index: usize,
    enabled: bool,
    context: &SchemaUiContext,
) {
    if let Some(profile) = context
        .connection_profiles
        .borrow_mut()
        .iter_mut()
        .find(|profile| profile.id == profile_id)
        && let Some(schema) = profile.schemas.get_mut(schema_index)
    {
        schema.enabled = enabled;
    }
    persist_and_notify(context);
}

/// Sets all schema checkboxes to the same state.
fn set_all_schema_entries_enabled(profile_id: u64, enabled: bool, context: &SchemaUiContext) {
    if let Some(profile) = context
        .connection_profiles
        .borrow_mut()
        .iter_mut()
        .find(|profile| profile.id == profile_id)
    {
        for schema in &mut profile.schemas {
            schema.enabled = enabled;
        }
    }
    persist_and_notify(context);
}

/// Starts schema discovery on a worker thread and applies results on the GTK thread.
fn refresh_found_schemas(
    profile_id: u64,
    context: SchemaUiContext,
    list_box: gtk::Box,
    status_label: gtk::Label,
    refresh_button: gtk::Button,
    select_all_button: gtk::Button,
    select_none_button: gtk::Button,
) {
    let Some(profile) = context
        .connection_profiles
        .borrow()
        .iter()
        .find(|profile| profile.id == profile_id)
        .cloned()
    else {
        return;
    };

    status_label.set_label("");
    refresh_button.set_sensitive(false);
    select_all_button.set_sensitive(false);
    select_none_button.set_sensitive(false);
    rebuild_schema_list(profile_id, &list_box, &context, SchemaListState::Refreshing);
    let (sender, receiver) = mpsc::channel();
    let started_at = Instant::now();
    std::thread::spawn(move || {
        let result = discover_schema_names(&profile);
        let _ = sender.send(result);
    });

    glib::timeout_add_local(Duration::from_millis(100), move || {
        match receiver.try_recv() {
            Ok(Ok(schema_names)) => {
                apply_discovered_schemas(profile_id, schema_names, &context);
                rebuild_schema_list(profile_id, &list_box, &context, SchemaListState::Ready);
                refresh_parent_panes(&context);
                refresh_button.set_sensitive(true);
                select_all_button.set_sensitive(true);
                select_none_button.set_sensitive(true);
                glib::ControlFlow::Break
            }
            Ok(Err(error)) => {
                show_schema_refresh_error(profile_id, &error, &list_box, &status_label, &context);
                refresh_button.set_sensitive(true);
                select_all_button.set_sensitive(true);
                select_none_button.set_sensitive(true);
                glib::ControlFlow::Break
            }
            Err(mpsc::TryRecvError::Empty) => {
                if started_at.elapsed() >= SCHEMA_REFRESH_TIMEOUT {
                    let error = String::from("Timed out while fetching schemas.");
                    show_schema_refresh_error(
                        profile_id,
                        &error,
                        &list_box,
                        &status_label,
                        &context,
                    );
                    refresh_button.set_sensitive(true);
                    select_all_button.set_sensitive(true);
                    select_none_button.set_sensitive(true);
                    glib::ControlFlow::Break
                } else {
                    glib::ControlFlow::Continue
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                show_schema_refresh_error(
                    profile_id,
                    "Schema refresh failed.",
                    &list_box,
                    &status_label,
                    &context,
                );
                refresh_button.set_sensitive(true);
                select_all_button.set_sensitive(true);
                select_none_button.set_sensitive(true);
                glib::ControlFlow::Break
            }
        }
    });
}

/// Shows schema refresh failures either inline or at the bottom of the manager.
fn show_schema_refresh_error(
    profile_id: u64,
    error: &str,
    list_box: &gtk::Box,
    status_label: &gtk::Label,
    context: &SchemaUiContext,
) {
    mark_schema_refresh_attempted(profile_id, context);
    if has_found_schemas(profile_id, context) {
        rebuild_schema_list(profile_id, list_box, context, SchemaListState::Ready);
        status_label.set_label(&format!("Error fetching schemas: {error}"));
    } else {
        status_label.set_label("");
        rebuild_schema_list(
            profile_id,
            list_box,
            context,
            SchemaListState::EmptyFoundError(error.to_string()),
        );
    }
}

/// Marks schema discovery as attempted even when the refresh failed.
fn mark_schema_refresh_attempted(profile_id: u64, context: &SchemaUiContext) {
    if let Some(profile) = context
        .connection_profiles
        .borrow_mut()
        .iter_mut()
        .find(|profile| profile.id == profile_id)
    {
        profile.schemas_fetched = true;
    }
    persist_and_notify(context);
}

/// Returns whether the profile currently has any discovered schema entries.
fn has_found_schemas(profile_id: u64, context: &SchemaUiContext) -> bool {
    context
        .connection_profiles
        .borrow()
        .iter()
        .find(|profile| profile.id == profile_id)
        .is_some_and(|profile| {
            profile
                .schemas
                .iter()
                .any(|schema| schema.source == ConnectionSchemaSource::Found)
        })
}

/// Performs database-specific schema discovery for one profile.
fn discover_schema_names(profile: &ConnectionProfile) -> Result<Vec<String>, String> {
    match profile.connection_type {
        ConnectionType::Sqlite => Ok(Vec::new()),
        ConnectionType::Odbc => query_execution::odbc::discover_schema_names(profile),
    }
}

/// Replaces found schemas with the latest discovery results.
fn apply_discovered_schemas(
    profile_id: u64,
    mut schema_names: Vec<String>,
    context: &SchemaUiContext,
) {
    schema_names.sort_by_key(|name| name.to_ascii_lowercase());
    schema_names.dedup_by(|left, right| left.eq_ignore_ascii_case(right));

    if let Some(profile) = context
        .connection_profiles
        .borrow_mut()
        .iter_mut()
        .find(|profile| profile.id == profile_id)
    {
        profile
            .schemas
            .retain(|schema| schema.source != ConnectionSchemaSource::Found);
        profile
            .schemas
            .extend(schema_names.into_iter().map(|name| ConnectionSchema {
                name,
                enabled: false,
                source: ConnectionSchemaSource::Found,
            }));
        profile.schemas_fetched = true;
    }
    persist_and_notify(context);
}

/// Persists connection changes and notifies the main app model.
fn persist_and_notify(context: &SchemaUiContext) {
    if context.persist_immediately {
        super::persist_connection_profiles(&context.connection_profiles);
    }
    (context.on_changed)(context.connection_profiles.borrow().clone());
}

/// Rebuilds the parent manage-connections panes after schema changes.
fn refresh_parent_panes(context: &SchemaUiContext) {
    super::refresh_connections_ui(
        &context.list_box,
        &context.detail_panel,
        context.connection_profiles.clone(),
        context.next_connection_id.clone(),
        context.on_changed.clone(),
        context.selected_connection_id.clone(),
        &context.window,
    );
}

#[cfg(test)]
mod tests {
    use super::{compact_schema_summary, driver_is_known_schema_capable};

    #[test]
    fn compact_schema_summary_limits_visible_names_and_reports_remaining_count() {
        let names = vec![
            "schema_1".to_string(),
            "schema_2".to_string(),
            "schema_3".to_string(),
            "schema_4".to_string(),
            "schema_5".to_string(),
            "schema_6".to_string(),
        ];

        /*
         * The manage-connections detail pane should not grow vertically with
         * every enabled schema. Keep the first few names visible, then show a
         * deterministic count so users know the list is intentionally compact.
         */
        assert_eq!(
            compact_schema_summary(&names, 3),
            "schema_1, schema_2, schema_3, +3 more"
        );
    }

    #[test]
    fn compact_schema_summary_uses_empty_state_when_no_schemas_are_enabled() {
        /*
         * A connection can have discovered schemas without any enabled schemas.
         * The detail pane should describe that state directly instead of
         * rendering a blank section that looks like a UI bug.
         */
        assert_eq!(compact_schema_summary(&[], 3), "No schemas enabled.");
    }

    #[test]
    fn known_schema_capable_driver_detection_uses_conservative_whitelist() {
        /*
         * SQLite and unknown ODBC drivers should not auto-enable schema support.
         * Users can still opt into schemas manually for unknown drivers, but
         * automatic enabling should be limited to driver families where Akhsia
         * knows database.schema.table-style namespaces are commonly supported.
         */
        assert!(!driver_is_known_schema_capable("SQLite"));
        assert!(!driver_is_known_schema_capable("SomeVendorOdbcDriver"));
        assert!(driver_is_known_schema_capable("SnowflakeDSIIDriver"));
        assert!(driver_is_known_schema_capable("PostgreSQL Unicode"));
        assert!(driver_is_known_schema_capable(
            "ODBC Driver 18 for SQL Server"
        ));
        assert!(driver_is_known_schema_capable("Databricks SQL Warehouse"));
    }
}
