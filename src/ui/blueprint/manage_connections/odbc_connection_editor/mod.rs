//! Blueprint-backed ODBC connection editor widget for connection management.
//!
//! This module provides a reusable widget that renders the ODBC connection
//! shell using a Blueprint template. The widget now owns the dynamic field
//! templates and rebuild behavior used by the legacy connection editor flow.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::state::{ConnectionFieldValue, ConnectionProfile};
use crate::ui::manage_connections::sqlite::{show_file_picker, update_metadata_label};
use crate::ui::manage_connections::update_file_path_display;

mod additional_properties;
use additional_properties::AdditionalPropertiesEditor;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint ODBC connection editor widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/manage_connections/odbc_connection_editor/odbc_connection_editor.blp"
    )]
    pub struct AkhOdbcConnectionEditor {
        #[template_child]
        pub missing_driver_label: TemplateChild<gtk::Label>,
        /// The saved driver of the edited profile when it is not installed here. Kept until another is chosen.
        pub(super) missing_driver: RefCell<Option<String>>,
        #[template_child]
        pub editor_list: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub driver_selector: TemplateChild<gtk::DropDown>,
        #[template_child]
        pub allow_writes_check: TemplateChild<gtk::CheckButton>,
        #[template_child]
        pub name_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub description_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub supports_schemas_check: TemplateChild<gtk::CheckButton>,
        #[template_child]
        pub dynamic_fields_host: TemplateChild<gtk::Box>,
        /// String model backing the driver dropdown.
        pub driver_selector_model: gtk::StringList,
        /// Live dynamic field widgets currently rendered for this editor.
        pub(super) field_widgets: Rc<RefCell<Vec<DialogFieldWidget>>>,
        /// Custom rows persist independently of known driver-field rebuilds.
        pub(super) additional_properties: RefCell<Option<AdditionalPropertiesEditor>>,
        /// Separate notebook page retained while switching connection types.
        pub(super) advanced_page: RefCell<Option<gtk::ScrolledWindow>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhOdbcConnectionEditor {
        const NAME: &'static str = "AkhOdbcConnectionEditor";
        type Type = super::AkhOdbcConnectionEditor;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhOdbcConnectionEditor {
        fn dispose(&self) {
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhOdbcConnectionEditor {}
    impl BoxImpl for AkhOdbcConnectionEditor {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed ODBC connection editor widget.
    pub struct AkhOdbcConnectionEditor(ObjectSubclass<imp::AkhOdbcConnectionEditor>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhOdbcConnectionEditor {
    /// Creates a new ODBC connection editor widget backed by the Blueprint template.
    ///
    /// The widget preserves the static ODBC editor controls and boxed-list shell
    /// while also building the current driver's dynamic rows into the template.
    pub(crate) fn new(existing_profile: Option<&ConnectionProfile>) -> Self {
        Self::with_drivers(existing_profile, &installed_odbc_drivers())
    }

    /// Creates the editor for a given list of installed drivers.
    fn with_drivers(existing_profile: Option<&ConnectionProfile>, drivers: &[String]) -> Self {
        let obj: AkhOdbcConnectionEditor = glib::Object::new();
        let imp = obj.imp();

        set_driver_names(&imp.driver_selector_model, drivers);
        imp.driver_selector
            .set_model(Some(&imp.driver_selector_model));

        imp.allow_writes_check.set_active(existing_profile.is_some_and(|profile| profile.allow_writes));

        if let Some(profile) = existing_profile {
            obj.set_name_text(&profile.name);
            obj.set_description_text(profile.description.as_deref().unwrap_or_default());
            let installed = set_driver_selector_to_name(
                imp.driver_selector.upcast_ref(),
                &imp.driver_selector_model,
                &profile.driver_name,
            );
            if !installed && !profile.driver_name.trim().is_empty() {
                // Leaving another driver selected would change the connection's driver when it is saved. A GTK
                // dropdown cannot be left with nothing selected, so the missing driver gets a marked first entry.
                imp.driver_selector_model.splice(0, 0, &[&format!("{} (not installed)", profile.driver_name)]);
                imp.driver_selector.set_selected(0);
                imp.missing_driver_label.set_label(&missing_driver_message(&profile.driver_name));
                imp.missing_driver_label.set_visible(true);
                imp.missing_driver.replace(Some(profile.driver_name.clone()));
            }
            obj.set_supports_schemas_visible_and_active(
                true,
                profile.supports_schemas,
            );
        } else {
            obj.set_supports_schemas_visible_and_active(true,
                driver_is_known_schema_capable(&selected_driver_name(&imp.driver_selector)));
        }

        let initial_field_values = existing_profile
            .map(profile_field_values)
            .unwrap_or_default();
        // A missing driver still has its own fields, so that the saved values stay in view.
        rebuild_dynamic_fields(
            imp.dynamic_fields_host.upcast_ref(),
            &imp.field_widgets,
            &obj.driver_name(),
            &initial_field_values,
            None,
        );

        let additional = AdditionalPropertiesEditor::new(existing_profile);
        additional.widget.set_margin_top(12);
        additional.widget.set_margin_bottom(12);
        additional.widget.set_margin_start(12);
        additional.widget.set_margin_end(12);
        let advanced_page = gtk::ScrolledWindow::builder()
            .hexpand(true).vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .child(&additional.widget).build();
        advanced_page.set_visible(true);
        imp.advanced_page.replace(Some(advanced_page));
        imp.additional_properties.replace(Some(additional));

        {
            let driver_selector = imp.driver_selector.clone();
            let supports_schemas_check = imp.supports_schemas_check.clone();
            let dynamic_fields_host = imp.dynamic_fields_host.clone();
            let field_widgets = imp.field_widgets.clone();
            let advanced_page = imp.advanced_page.borrow().as_ref().unwrap().downgrade();
            let editor = obj.downgrade();
            imp.driver_selector.connect_selected_notify(move |_| {
                let Some(editor) = editor.upgrade() else { return };
                let driver_name = editor.driver_name();
                editor.imp().missing_driver_label.set_visible(editor.installed_driver_name().is_empty() && !driver_name.is_empty());
                let current_values = current_field_values(&field_widgets);
                rebuild_dynamic_fields(
                    dynamic_fields_host.upcast_ref(),
                    &field_widgets,
                    &driver_name,
                    &current_values,
                    None,
                );
                let schema_capable = driver_is_known_schema_capable(&driver_name);
                if let Some(page) = advanced_page.upgrade() { page.set_visible(true); }
                supports_schemas_check.set_visible(true);
                supports_schemas_check.set_active(schema_capable);
            });
        }

        obj
    }

    /// Returns the independent Advanced Properties page without recreating its controls.
    pub(crate) fn advanced_properties_page(&self) -> gtk::ScrolledWindow {
        self.imp().advanced_page.borrow().as_ref().unwrap().clone()
    }

    /// Builds a complete profile, including custom values and their privacy metadata.
    pub(crate) fn profile_from_controls(&self, profile_id: u64, existing: Option<&ConnectionProfile>) -> ConnectionProfile {
        let mut profile = editor_profile_from_controls(
            profile_id, self.driver_selector(), self.name_entry(), self.description_entry(),
            self.allow_writes_check(), self.supports_schemas_check(), &self.field_widgets(), existing,
        );
        profile.driver_name = self.driver_name();
        if profile.connection_type == crate::state::ConnectionType::Odbc {
            if let Some(additional) = self.imp().additional_properties.borrow().as_ref() {
                profile.fields.extend(additional.fields());
            }
        }
        profile
    }

    /// Copies the connection settings currently typed in the dialog (saved or not) into a
    /// draft profile, leaving its schemas alone, so schema discovery uses the live values.
    pub(crate) fn sync_draft_connection(&self, drafts: &Rc<RefCell<Vec<ConnectionProfile>>>, profile_id: u64) {
        let current = self.profile_from_controls(profile_id, None);
        if let Some(draft) = drafts.borrow_mut().iter_mut().find(|profile| profile.id == profile_id) {
            draft.connection_type = current.connection_type;
            draft.driver_name = current.driver_name;
            draft.fields = current.fields;
            draft.allow_writes = current.allow_writes;
        }
    }

    /// Validates the final keyword set before Save, also catching conflicts with known controls.
    pub(crate) fn validate_additional_properties(&self) -> Result<(), String> {
        if self.installed_driver_name().is_empty() {
            return Err(match self.imp().missing_driver.borrow().as_deref() {
                Some(name) => missing_driver_message(name),
                None => String::from("Select an installed ODBC driver."),
            });
        }
        crate::odbc_properties::validate_fields(&self.profile_from_controls(0, None).fields)
    }

    /// The selected installed driver, or nothing while the entry for a missing driver is selected.
    fn installed_driver_name(&self) -> String {
        if self.imp().missing_driver.borrow().is_some() && self.driver_selector().selected() == 0 {
            return String::new();
        }
        selected_driver_name(self.driver_selector())
    }

    /// The connection's driver: the selected one, or else the saved one that is not installed here.
    fn driver_name(&self) -> String {
        let installed = self.installed_driver_name();
        if !installed.is_empty() { return installed; }
        self.imp().missing_driver.borrow().clone().unwrap_or_default()
    }

    /// Sets the name field text.
    pub(crate) fn set_name_text(&self, text: &str) {
        self.imp().name_entry.set_text(text);
    }

    /// Sets the description field text.
    pub(crate) fn set_description_text(&self, text: &str) {
        self.imp().description_entry.set_text(text);
    }

    /// Sets the schema-support checkbox visibility and active state together.
    fn set_supports_schemas_visible_and_active(&self, visible: bool, active: bool) {
        let supports_schemas_check = &self.imp().supports_schemas_check;
        supports_schemas_check.set_visible(visible);
        supports_schemas_check.set_active(visible && active);
    }

    #[cfg(test)]
    /// Returns the boxed-list widget for testing.
    pub(crate) fn editor_list(&self) -> &gtk::ListBox {
        &self.imp().editor_list
    }

    /// Returns the driver selector for testing.
    pub(crate) fn driver_selector(&self) -> &gtk::DropDown {
        &self.imp().driver_selector
    }

    /// Returns the driver selector model for testing and selector wiring.
    pub(crate) fn driver_selector_model(&self) -> &gtk::StringList {
        &self.imp().driver_selector_model
    }

    /// Returns the explicit write-permission control used when building connection profiles.
    pub(crate) fn allow_writes_check(&self) -> &gtk::CheckButton {
        &self.imp().allow_writes_check
    }

    /// Returns the name entry field for testing.
    pub(crate) fn name_entry(&self) -> &gtk::Entry {
        &self.imp().name_entry
    }

    /// Returns the description entry field for testing.
    pub(crate) fn description_entry(&self) -> &gtk::Entry {
        &self.imp().description_entry
    }

    /// Returns the schema-support checkbox for testing.
    pub(crate) fn supports_schemas_check(&self) -> &gtk::CheckButton {
        &self.imp().supports_schemas_check
    }

    #[cfg(test)]
    /// Returns the dynamic field host container for testing.
    pub(crate) fn dynamic_fields_host(&self) -> &gtk::Box {
        &self.imp().dynamic_fields_host
    }

    /// Returns the live dynamic field widgets for testing and validation.
    pub(crate) fn field_widgets(&self) -> Rc<RefCell<Vec<DialogFieldWidget>>> {
        self.imp().field_widgets.clone()
    }
}

/// Returns whether a driver name should be treated as the built-in SQLite path.
fn is_sqlite_driver(driver_name: &str) -> bool {
    driver_name.eq_ignore_ascii_case("sqlite")
}

/// Returns whether a selected driver is known to support real schemas.
fn driver_is_known_schema_capable(driver_name: &str) -> bool {
    if is_sqlite_driver(driver_name) {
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

/// Queries the installed ODBC driver list from the driver manager.
pub(crate) fn installed_odbc_drivers() -> Vec<String> {
    let Ok(environment) = odbc_api::Environment::new() else {
        return Vec::new();
    };

    let Ok(drivers) = environment.drivers() else {
        return Vec::new();
    };

    let mut names: Vec<String> = drivers
        .into_iter()
        .map(|driver| driver.description)
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Lists only drivers reported by the ODBC driver manager. Native SQLite belongs
/// to the separate connection-type selector, never this driver list.
pub(crate) fn populate_driver_selector(selector: &gtk::StringList) {
    set_driver_names(selector, &installed_odbc_drivers());
}

/// Replaces the listed drivers.
fn set_driver_names(selector: &gtk::StringList, drivers: &[String]) {
    let names: Vec<_> = drivers.iter().map(String::as_str).collect();
    selector.splice(0, selector.n_items(), &names);
}

/// Explains why a saved connection has no driver selected.
fn missing_driver_message(driver_name: &str) -> String {
    format!("The saved ODBC driver “{driver_name}” is not installed on this computer. Select an installed driver.")
}

/// Selects the given driver name in the combo box when that driver is available, and says whether it was.
pub(crate) fn set_driver_selector_to_name(
    selector: &gtk::DropDown,
    model: &gtk::StringList,
    driver_name: &str,
) -> bool {
    // Saved names never add synthetic entries to the installed-driver list.
    let position = find_string_in_model(model, driver_name);
    if let Some(position) = position {
        selector.set_selected(position);
    }
    position.is_some()
}

/// Returns the currently selected driver name.
pub(crate) fn selected_driver_name(selector: &gtk::DropDown) -> String {
    if selector.selected() == gtk::INVALID_LIST_POSITION {
        return String::new();
    }
    selector
        .selected_item()
        .and_then(|item| item.downcast::<gtk::StringObject>().ok())
        .map(|value| value.string().to_string())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_default()
}

/// Finds the first matching string in the model and returns its position.
fn find_string_in_model(model: &gtk::StringList, needle: &str) -> Option<u32> {
    for position in 0..model.n_items() {
        if model.string(position).as_deref() == Some(needle) {
            return Some(position);
        }
    }
    None
}

/// Describes one editable field template rendered for a connection driver.
#[derive(Clone)]
pub(crate) struct ConnectionFieldTemplate {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) required: bool,
    pub(crate) mask_in_ui: bool,
    pub(crate) exclude_from_export: bool,
    pub(crate) kind: ConnectionFieldKind,
}

/// Defines how one connection field is rendered in the add-connection dialog.
#[derive(Clone)]
pub(crate) enum ConnectionFieldKind {
    /// Renders a standard free-form text entry.
    Text { placeholder: String },
    /// Renders a read-only file path display with a browse button.
    FilePath,
    /// Renders a constrained choice selector.
    Choice { options: Vec<&'static str> },
}

/// Stores one live dialog widget together with its template metadata.
pub(crate) enum DialogFieldWidget {
    /// Stores a free-form text entry field.
    Entry {
        template: ConnectionFieldTemplate,
        widget: gtk::Entry,
    },
    /// Stores a read-only file path selected through a file chooser.
    FilePath {
        template: ConnectionFieldTemplate,
        value: Rc<RefCell<String>>,
    },
    /// Stores a combo-box choice field.
    Choice {
        template: ConnectionFieldTemplate,
        widget: gtk::DropDown,
    },
}

impl DialogFieldWidget {
    /// Returns the template associated with the live dialog widget.
    pub(crate) fn template(&self) -> &ConnectionFieldTemplate {
        match self {
            DialogFieldWidget::Entry { template, .. }
            | DialogFieldWidget::FilePath { template, .. }
            | DialogFieldWidget::Choice { template, .. } => template,
        }
    }

    /// Returns the current string value from the live dialog widget.
    pub(crate) fn value(&self) -> String {
        match self {
            DialogFieldWidget::Entry { widget, .. } => widget.text().to_string(),
            DialogFieldWidget::FilePath { value, .. } => value.borrow().clone(),
            DialogFieldWidget::Choice { widget, .. } => widget
                .selected_item()
                .and_then(|item| item.downcast::<gtk::StringObject>().ok())
                .map(|value| value.string().to_string())
                .unwrap_or_default(),
        }
    }
}

/// Rebuilds the dynamic field list for the selected driver.
pub(crate) fn rebuild_dynamic_fields(
    host: &gtk::Box,
    field_widgets: &Rc<RefCell<Vec<DialogFieldWidget>>>,
    driver_name: &str,
    initial_field_values: &HashMap<String, String>,
    on_changed: Option<Rc<dyn Fn()>>,
) {
    let previous_values = if field_widgets.borrow().is_empty() {
        initial_field_values.clone()
    } else {
        current_field_values(field_widgets)
    };
    clear_children(host);
    field_widgets.borrow_mut().clear();

    let heading = gtk::Label::new(Some("Connection Fields"));
    heading.add_css_class("title-4");
    heading.set_xalign(0.0);
    host.append(&heading);

    let grid = gtk::Grid::new();
    grid.set_row_spacing(8);
    grid.set_column_spacing(12);
    host.append(&grid);

    let templates = field_templates_for_driver(
        driver_name,
        previous_values
            .get("snowflake_authentication_mode")
            .map(String::as_str),
    );

    for (index, template) in templates.into_iter().enumerate() {
        let label = gtk::Label::new(Some(&template.display_label()));
        label.set_xalign(0.0);
        grid.attach(&label, 0, index as i32, 1, 1);

        match template.kind.clone() {
            ConnectionFieldKind::Text { placeholder } => {
                let entry = gtk::Entry::new();
                entry.set_placeholder_text(Some(&placeholder));
                if template.mask_in_ui {
                    /*
                     * Keep secret values readable by the code while presenting
                     * only placeholder glyphs to the user during normal app use.
                     */
                    entry.set_visibility(false);
                    entry.set_invisible_char(Some('*'));
                    entry.set_input_purpose(gtk::InputPurpose::Password);
                }
                if let Some(existing_value) = previous_values.get(&template.key) {
                    entry.set_text(existing_value);
                }
                if let Some(on_changed) = on_changed.as_ref() {
                    let on_changed = on_changed.clone();
                    entry.connect_changed(move |_| on_changed());
                }
                grid.attach(&entry, 1, index as i32, 1, 1);
                field_widgets.borrow_mut().push(DialogFieldWidget::Entry {
                    template,
                    widget: entry,
                });
            }
            ConnectionFieldKind::FilePath => {
                attach_file_path_editor_row(
                    &grid,
                    index as i32,
                    template,
                    &previous_values,
                    field_widgets,
                    on_changed.clone(),
                );
            }
            ConnectionFieldKind::Choice { options } => {
                let model = gtk::StringList::new(&[]);
                for option in options {
                    model.append(option);
                }

                let selector = gtk::DropDown::new(Some(model.clone()), None::<&gtk::Expression>);
                let selected_value = previous_values.get(&template.key).cloned().or_else(|| {
                    selector
                        .selected_item()
                        .and_then(|item| item.downcast::<gtk::StringObject>().ok())
                        .map(|value| value.string().to_string())
                });
                if let Some(selected_value) = selected_value {
                    let active_index =
                        template_choice_index(&template, selected_value.as_str()).unwrap_or(0);
                    selector.set_selected(active_index);
                } else {
                    selector.set_selected(0);
                }

                if template.key == "snowflake_authentication_mode" {
                    let host = host.clone();
                    let field_widgets = field_widgets.clone();
                    let driver_name = driver_name.to_string();
                    let initial_field_values = previous_values.clone();
                    let on_changed = on_changed.clone();
                    selector.connect_selected_notify(move |_| {
                        rebuild_dynamic_fields(
                            &host,
                            &field_widgets,
                            &driver_name,
                            &initial_field_values,
                            on_changed.clone(),
                        );
                        if let Some(on_changed) = on_changed.as_ref() {
                            on_changed();
                        }
                    });
                } else if let Some(on_changed) = on_changed.as_ref() {
                    let on_changed = on_changed.clone();
                    selector.connect_selected_notify(move |_| on_changed());
                }

                grid.attach(&selector, 1, index as i32, 1, 1);
                field_widgets.borrow_mut().push(DialogFieldWidget::Choice {
                    template,
                    widget: selector,
                });
            }
        }
    }
}

/// Returns field templates based on the selected ODBC driver description.
fn field_templates_for_driver(
    driver_name: &str,
    selected_auth_mode: Option<&str>,
) -> Vec<ConnectionFieldTemplate> {
    let lower = driver_name.to_ascii_lowercase();

    if lower.contains("snowflake") {
        let auth_mode = selected_auth_mode.unwrap_or("externalbrowser");
        let mut fields = vec![
            text_field_template("server", "Server", true, "xy12345.snowflakecomputing.com"),
            text_field_template("database", "Database", true, "ANALYTICS"),
            text_field_template("warehouse", "Warehouse", true, "REPORTING_WH"),
            text_field_template("role", "Role", false, "REPORT_READER"),
            choice_field_template(
                "snowflake_authentication_mode",
                "Authentication Mode",
                true,
                vec![
                    "snowflake",
                    "externalbrowser",
                    "okta",
                    "oauth",
                    "oauth_client_credentials",
                    "snowflake_jwt",
                    "programmatic_access_token",
                    "WORKLOAD_IDENTITY",
                ],
            ),
        ];
        fields.extend(snowflake_auth_fields(auth_mode));
        return fields;
    }

    if lower.contains("postgres") {
        return vec![
            text_field_template("server", "Server", true, "localhost"),
            text_field_template("port", "Port", true, "5432"),
            text_field_template("database", "Database", true, "reporting"),
            text_field_template("user", "User Name", true, "report_user"),
        ];
    }

    if lower.contains("mysql") || lower.contains("mariadb") {
        return vec![
            text_field_template("server", "Server", true, "localhost"),
            text_field_template("port", "Port", true, "3306"),
            text_field_template("database", "Database", true, "reporting"),
            text_field_template("user", "User Name", true, "report_user"),
        ];
    }

    if is_sqlite_driver(driver_name) {
        return vec![file_path_field_template(
            "database_file",
            "Database File",
            true,
        )];
    }

    vec![
        text_field_template("server", "Server", true, "Server or host name"),
        text_field_template("database", "Database", false, "Database name"),
        text_field_template("user", "User Name", false, "Optional"),
    ]
}

/// A field a connection with some driver has, without the widgets that edit it.
pub(crate) struct ConnectionFieldChoice {
    pub(crate) key: String,
    pub(crate) label: String,
    pub(crate) required: bool,
    pub(crate) mask_in_ui: bool,
    pub(crate) exclude_from_export: bool,
    /// The values to choose from. Empty for free text.
    pub(crate) options: Vec<String>,
}

/// The fields of a connection with `driver_name`, as the editor shows them.
pub(crate) fn connection_field_choices(driver_name: &str, selected_auth_mode: Option<&str>) -> Vec<ConnectionFieldChoice> {
    field_templates_for_driver(driver_name, selected_auth_mode)
        .into_iter()
        .map(|template| ConnectionFieldChoice {
            label: template.display_label(),
            key: template.key,
            required: template.required,
            mask_in_ui: template.mask_in_ui,
            exclude_from_export: template.exclude_from_export,
            options: match template.kind {
                ConnectionFieldKind::Choice { options } => options.into_iter().map(str::to_owned).collect(),
                _ => Vec::new(),
            },
        })
        .collect()
}

/// Returns the exact driver keywords owned by the current main-panel controls.
/// Runtime uses these same definitions so new controls cannot silently become
/// overridable merely because a saved profile predates the field.
pub(crate) fn main_panel_odbc_keywords(driver_name: &str, fields: &[ConnectionFieldValue]) -> Vec<&'static str> {
    let auth = fields.iter().find(|field| field.key == "snowflake_authentication_mode")
        .map(|field| field.value.as_str());
    field_templates_for_driver(driver_name, auth).iter()
        .filter_map(|template| crate::odbc_properties::known_keyword(&template.key)).collect()
}

/// Returns the authentication-specific Snowflake fields for the selected mode.
fn snowflake_auth_fields(auth_mode: &str) -> Vec<ConnectionFieldTemplate> {
    match auth_mode {
        "snowflake" => vec![
            text_field_template("user", "User Name", true, "report_user"),
            text_field_template("password", "Password", true, "Required"),
        ],
        "externalbrowser" => vec![text_field_template("user", "User Name", false, "Optional")],
        "okta" => vec![
            text_field_template("okta_url", "Okta URL", true, "https://company.okta.com"),
            text_field_template("user", "User Name", true, "report_user"),
            text_field_template("password", "Password", true, "Required"),
        ],
        "oauth" => vec![text_field_template(
            "token",
            "OAuth Token",
            true,
            "Required",
        )],
        "oauth_client_credentials" => vec![
            text_field_template("oauth_client_id", "OAuth Client ID", true, "Required"),
            text_field_template(
                "oauth_client_secret",
                "OAuth Client Secret",
                true,
                "Required",
            ),
            text_field_template(
                "oauth_token_request_url",
                "Token Request URL",
                true,
                "https://...",
            ),
            text_field_template("oauth_scope", "OAuth Scope", false, "Optional"),
        ],
        "snowflake_jwt" => vec![
            text_field_template("user", "User Name", true, "report_user"),
            text_field_template(
                "private_key_file",
                "Private Key File",
                true,
                "/path/to/rsa_key.p8",
            ),
            text_field_template(
                "private_key_password",
                "Private Key Password",
                false,
                "Optional",
            ),
        ],
        "programmatic_access_token" => {
            vec![text_field_template("token", "PAT Token", true, "Required")]
        }
        "WORKLOAD_IDENTITY" => vec![
            choice_field_template(
                "workload_identity_provider",
                "Workload Identity Provider",
                true,
                vec!["AWS", "AZURE", "GCP", "OIDC"],
            ),
            text_field_template("token", "OIDC Token", false, "Required for OIDC"),
        ],
        _ => Vec::new(),
    }
}

/// Creates one text-field template entry.
fn text_field_template(
    key: &str,
    label: &str,
    required: bool,
    placeholder: &str,
) -> ConnectionFieldTemplate {
    let mask_in_ui = should_mask_connection_field_in_ui(key);
    let exclude_from_export = should_exclude_connection_field_from_export(key);
    ConnectionFieldTemplate {
        key: key.to_string(),
        label: label.to_string(),
        required,
        mask_in_ui,
        exclude_from_export,
        kind: ConnectionFieldKind::Text {
            placeholder: placeholder.to_string(),
        },
    }
}

/// Creates one choice-field template entry.
fn choice_field_template(
    key: &str,
    label: &str,
    required: bool,
    options: Vec<&'static str>,
) -> ConnectionFieldTemplate {
    ConnectionFieldTemplate {
        key: key.to_string(),
        label: label.to_string(),
        required,
        mask_in_ui: false,
        exclude_from_export: false,
        kind: ConnectionFieldKind::Choice { options },
    }
}

impl ConnectionFieldTemplate {
    /// Returns the label to display in the form, including required marker.
    pub(crate) fn display_label(&self) -> String {
        if self.required {
            format!("{} *", self.label)
        } else {
            self.label.clone()
        }
    }
}

/// Returns the current field values before a dynamic rebuild.
pub(crate) fn current_field_values(
    field_widgets: &Rc<RefCell<Vec<DialogFieldWidget>>>,
) -> HashMap<String, String> {
    field_widgets
        .borrow()
        .iter()
        .map(|widget| (widget.template().key.clone(), widget.value()))
        .collect()
}

/// Builds a draft profile from the current connection editor controls.
pub(crate) fn editor_profile_from_controls(
    profile_id: u64,
    driver_selector: &gtk::DropDown,
    name_entry: &gtk::Entry,
    description_entry: &gtk::Entry,
    allow_writes_check: &gtk::CheckButton,
    supports_schemas_check: &gtk::CheckButton,
    field_widgets: &Rc<RefCell<Vec<DialogFieldWidget>>>,
    existing_profile: Option<&ConnectionProfile>,
) -> ConnectionProfile {
    let driver_name = selected_driver_name(driver_selector);
    // Even an installed ODBC driver literally named SQLite uses the ODBC backend.
    let connection_type = crate::state::ConnectionType::Odbc;
    let fields = field_widgets
        .borrow()
        .iter()
        .map(|widget| {
            let template = widget.template().clone();
            ConnectionFieldValue {
                key: template.key.clone(),
                label: template.display_label(),
                value: widget.value(),
                required: template.required,
                mask_in_ui: template.mask_in_ui,
                exclude_from_export: template.exclude_from_export,
            }
        })
        .collect();

    ConnectionProfile {
        id: profile_id,
        name: name_entry.text().trim().to_string(),
        description: optional_text(description_entry.text().trim()),
        connection_type,
        driver_name,
        fields,
        allow_writes: allow_writes_check.is_active(),
        supports_schemas: supports_schemas_check.is_visible()
            && supports_schemas_check.is_active()
            && connection_type == crate::state::ConnectionType::Odbc,
        schemas: existing_profile
            .map(|profile| profile.schemas.clone())
            .unwrap_or_default(),
        schemas_fetched: existing_profile
            .map(|profile| profile.schemas_fetched)
            .unwrap_or(false),
    }
}

#[cfg(test)]
/// Builds the live validator used to enable or disable the editor's primary action.
pub(crate) fn build_connection_editor_validation_updater(
    name_entry: gtk::Entry,
    field_widgets: Rc<RefCell<Vec<DialogFieldWidget>>>,
    create_button: gtk::Button,
) -> Rc<dyn Fn()> {
    Rc::new(move || {
        let can_create = !name_entry.text().trim().is_empty()
            && field_widgets
                .borrow()
                .iter()
                .all(|widget| !widget.template().required || !widget.value().trim().is_empty());
        create_button.set_sensitive(can_create);
    })
}

/// Returns the option index for a choice field, defaulting to the first entry.
fn template_choice_index(template: &ConnectionFieldTemplate, value: &str) -> Option<u32> {
    match &template.kind {
        ConnectionFieldKind::Choice { options } => options
            .iter()
            .position(|candidate| *candidate == value)
            .map(|index| index as u32),
        ConnectionFieldKind::Text { .. } | ConnectionFieldKind::FilePath => None,
    }
}

/// Converts one saved connection profile into a key/value map for editor prefilling.
fn profile_field_values(profile: &ConnectionProfile) -> HashMap<String, String> {
    profile
        .fields
        .iter()
        .map(|field| (field.key.clone(), field.value.clone()))
        .collect()
}

/// Removes all children from a GTK box before rebuilding its contents.
fn clear_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Converts an optional text field into an owned optional string.
fn optional_text(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

/// Returns whether a field should be masked while the application is running.
fn should_mask_connection_field_in_ui(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.contains("password") || key.contains("secret") || key.contains("token")
}

/// Returns whether a field should be stripped from exported connection definitions.
fn should_exclude_connection_field_from_export(key: &str) -> bool {
    let key = key.to_ascii_lowercase();

    /*
     * Exported connection definitions should only contain structural
     * connectivity data, never secrets, usernames, or machine-specific key
     * file paths.
     */
    should_mask_connection_field_in_ui(&key) || key == "user" || key == "private_key_file"
}

/// Creates one read-only file-path field template entry.
fn file_path_field_template(key: &str, label: &str, required: bool) -> ConnectionFieldTemplate {
    ConnectionFieldTemplate {
        key: key.to_string(),
        label: label.to_string(),
        required,
        mask_in_ui: false,
        exclude_from_export: should_exclude_connection_field_from_export(key),
        kind: ConnectionFieldKind::FilePath,
    }
}

/// Attaches one read-only file path editor row to the grid.
fn attach_file_path_editor_row(
    grid: &gtk::Grid,
    row_index: i32,
    template: ConnectionFieldTemplate,
    previous_values: &HashMap<String, String>,
    field_widgets: &Rc<RefCell<Vec<DialogFieldWidget>>>,
    on_changed: Option<Rc<dyn Fn()>>,
) {
    let value = Rc::new(RefCell::new(
        previous_values
            .get(&template.key)
            .cloned()
            .unwrap_or_default(),
    ));
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_hexpand(true);

    let display = gtk::Label::new(None);
    display.set_xalign(0.0);
    display.set_hexpand(true);
    display.set_selectable(true);
    display.set_single_line_mode(true);
    display.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    display.set_width_chars(56);
    display.set_max_width_chars(56);
    update_file_path_display(&display, &value.borrow());

    let metadata = gtk::Label::new(None);
    metadata.set_xalign(0.0);
    metadata.set_wrap(true);
    metadata.set_selectable(true);
    update_metadata_label(&metadata, &value.borrow());

    let browse_button = gtk::Button::with_label("Browse");
    {
        let display = display.clone();
        let metadata = metadata.clone();
        let value = value.clone();
        let on_changed = on_changed.clone();
        browse_button.connect_clicked(move |button| {
            let Some(root) = button.root() else {
                return;
            };
            let Ok(window) = root.downcast::<gtk::Window>() else {
                return;
            };

            show_file_picker(
                &window,
                value.clone(),
                display.clone(),
                metadata.clone(),
                on_changed.clone(),
            );
        });
    }

    let file_path_column = gtk::Box::new(gtk::Orientation::Vertical, 6);
    row.append(&display);
    row.append(&browse_button);
    file_path_column.append(&row);
    file_path_column.append(&metadata);
    grid.attach(&file_path_column, 1, row_index, 1, 1);
    field_widgets
        .borrow_mut()
        .push(DialogFieldWidget::FilePath { template, value });
}

#[cfg(test)]
mod tests {
    /// Discovery must be the sole source of dropdown entries. An empty driver
    /// list must not acquire a synthetic native SQLite fallback.
    #[gtk::test]
    fn driver_selector_contains_only_installed_odbc_drivers() {
        let model = gtk::StringList::new(&["stale entry"]);
        populate_driver_selector(&model);
        let actual: Vec<_> = (0..model.n_items()).map(|index| model.string(index).unwrap().to_string()).collect();
        assert_eq!(actual, installed_odbc_drivers());
        let selector = gtk::DropDown::new(Some(model.clone()), None::<gtk::Expression>);
        set_driver_selector_to_name(&selector, &model, "Definitely unavailable test driver");
        assert_eq!(model.n_items() as usize, actual.len());
        let empty = gtk::DropDown::new(Some(gtk::StringList::new(&[])), None::<gtk::Expression>);
        assert_eq!(selected_driver_name(&empty), "");

        // A real ODBC driver can itself be named SQLite. Its name must not
        // change the backend selected by the outer connection-type control.
        let editor = AkhOdbcConnectionEditor::new(None);
        editor.driver_selector_model().append("SQLite");
        set_driver_selector_to_name(editor.driver_selector(), editor.driver_selector_model(), "SQLite");
        assert_eq!(editor.profile_from_controls(1, None).connection_type, crate::state::ConnectionType::Odbc);
        assert!(editor.advanced_properties_page().is_visible());
    }

    /// Custom properties must survive editor save/rebuild paths instead of being dropped by templates.
    #[gtk::test]
    fn additional_properties_survive_driver_rebuild_and_profile_save() {
        let mut profile = sample_odbc_profile();
        for (key, value, secret) in [("Vendor.MixedCase", " value;with}braces ", false),
            ("VendorToken", "private-value", true)] {
            profile.fields.push(ConnectionFieldValue {
                key: format!("odbc_property:{key}"), label: key.to_string(), value: value.to_string(),
                required: false, mask_in_ui: secret, exclude_from_export: secret,
            });
        }
        let editor = sample_editor(&profile);
        editor.validate_additional_properties().unwrap();
        editor.driver_selector_model().append("SQLite");
        set_driver_selector_to_name(editor.driver_selector(), editor.driver_selector_model(), "SQLite");
        assert!(editor.advanced_properties_page().is_visible());
        // Changing the driver rebuilds known fields. Independent custom controls
        // must keep exact values and privacy choices through that rebuild.
        set_driver_selector_to_name(editor.driver_selector(), editor.driver_selector_model(), "SnowflakeDSIIDriver");
        let saved = editor.profile_from_controls(profile.id, Some(&profile));
        for original in profile.fields.iter().filter(|field| field.key.starts_with("odbc_property:")) {
            let restored = saved.fields.iter().find(|field| field.key == original.key).unwrap();
            assert_eq!(restored.value, original.value);
            assert_eq!(restored.mask_in_ui, original.mask_in_ui);
            assert_eq!(restored.exclude_from_export, original.exclude_from_export);
        }
    }

    /// The UI should explain conflicts before Save, in addition to runtime stripping.
    #[gtk::test]
    fn additional_properties_validation_rejects_main_field_conflicts() {
        let mut profile = sample_odbc_profile();
        profile.fields.push(ConnectionFieldValue {
            key: String::from("odbc_property:HOST"), label: String::from("HOST"),
            value: String::from("override"), required: false, mask_in_ui: false, exclude_from_export: false,
        });
        let editor = sample_editor(&profile);
        assert!(editor.validate_additional_properties().unwrap_err().contains("duplicates"));
    }

    /// Persist the access choice through the actual profile-building path; the checkbox must
    /// default off and appear immediately above schema support without replacing Safe Mode.
    #[gtk::test]
    fn access_mode_control_round_trips_through_odbc_profile() {
        let editor = AkhOdbcConnectionEditor::new(None);
        assert!(!editor.allow_writes_check().is_active());
        let row = editor.editor_list().row_at_index(3).unwrap();
        assert!(editor.allow_writes_check().is_ancestor(&row));
        let mut profile = sample_odbc_profile();
        profile.allow_writes = true;
        let editor = sample_editor(&profile);
        assert!(editor.allow_writes_check().is_active());
        let rebuilt = super::editor_profile_from_controls(profile.id, editor.driver_selector(),
            editor.name_entry(), editor.description_entry(), editor.allow_writes_check(),
            editor.supports_schemas_check(), &editor.field_widgets(), Some(&profile));
        assert!(rebuilt.allow_writes);
        editor.allow_writes_check().set_active(false);
        let rebuilt = super::editor_profile_from_controls(profile.id, editor.driver_selector(),
            editor.name_entry(), editor.description_entry(), editor.allow_writes_check(),
            editor.supports_schemas_check(), &editor.field_widgets(), Some(&profile));
        assert!(!rebuilt.allow_writes);
    }

    use super::*;
    use crate::state::{ConnectionFieldValue, ConnectionType};

    /// A connection whose driver is missing here, such as one set up on another computer, must keep its driver.
    #[gtk::test]
    fn a_saved_driver_that_is_not_installed_is_not_replaced() {
        let profile = sample_odbc_profile();
        let editor = AkhOdbcConnectionEditor::with_drivers(Some(&profile), &[String::from("SQL Server")]);
        assert_eq!(selected_driver_name(editor.driver_selector()), "SnowflakeDSIIDriver (not installed)");
        assert!(editor.imp().missing_driver_label.get_visible());
        assert!(editor.validate_additional_properties().unwrap_err().contains(&profile.driver_name));
        assert_eq!(editor.profile_from_controls(profile.id, Some(&profile)).driver_name, profile.driver_name);
        // The saved driver's own fields stay in view, with their values.
        assert!(find_choice_widget(&editor, "snowflake_authentication_mode").is_some());
        assert_eq!(find_text_widget(&editor, "server").unwrap().text(), "xy12345.snowflakecomputing.com");
        // Choosing an installed driver clears the notice.
        editor.driver_selector().set_selected(1);
        assert!(!editor.imp().missing_driver_label.get_visible());
        editor.validate_additional_properties().unwrap();
        assert_eq!(editor.profile_from_controls(profile.id, Some(&profile)).driver_name, "SQL Server");
        // Going back to the saved driver restores it, and the notice.
        editor.driver_selector().set_selected(0);
        assert!(editor.imp().missing_driver_label.get_visible());
        assert_eq!(editor.profile_from_controls(profile.id, Some(&profile)).driver_name, profile.driver_name);
    }

    /// The editor for a sample profile on a computer that has its driver, whatever is installed on this one.
    fn sample_editor(profile: &ConnectionProfile) -> AkhOdbcConnectionEditor {
        AkhOdbcConnectionEditor::with_drivers(Some(profile), &[String::from("SnowflakeDSIIDriver")])
    }

    fn sample_odbc_profile() -> ConnectionProfile {
        ConnectionProfile {
            id: 7,
            name: String::from("Warehouse"),
            description: Some(String::from("Snowflake connection")),
            connection_type: ConnectionType::Odbc,
            driver_name: String::from("SnowflakeDSIIDriver"),
            fields: vec![
                ConnectionFieldValue {
                    key: String::from("server"),
                    label: String::from("Server"),
                    value: String::from("xy12345.snowflakecomputing.com"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
                ConnectionFieldValue {
                    key: String::from("database"),
                    label: String::from("Database"),
                    value: String::from("ANALYTICS"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
                ConnectionFieldValue {
                    key: String::from("warehouse"),
                    label: String::from("Warehouse"),
                    value: String::from("REPORTING_WH"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
                ConnectionFieldValue {
                    key: String::from("role"),
                    label: String::from("Role"),
                    value: String::from("REPORT_READER"),
                    required: false,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
                ConnectionFieldValue {
                    key: String::from("snowflake_authentication_mode"),
                    label: String::from("Authentication Mode *"),
                    value: String::from("oauth_client_credentials"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
                ConnectionFieldValue {
                    key: String::from("oauth_client_id"),
                    label: String::from("OAuth Client ID"),
                    value: String::from("client-id"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
                ConnectionFieldValue {
                    key: String::from("oauth_client_secret"),
                    label: String::from("OAuth Client Secret"),
                    value: String::from("client-secret"),
                    required: true,
                    mask_in_ui: true,
                    exclude_from_export: true,
                },
                ConnectionFieldValue {
                    key: String::from("oauth_token_request_url"),
                    label: String::from("Token Request URL"),
                    value: String::from("https://tenant.snowflakecomputing.com/oauth/token"),
                    required: true,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
                ConnectionFieldValue {
                    key: String::from("oauth_scope"),
                    label: String::from("OAuth Scope"),
                    value: String::from("session:role:report_reader"),
                    required: false,
                    mask_in_ui: false,
                    exclude_from_export: false,
                },
            ],
            allow_writes: false,
            supports_schemas: true,
            schemas: Vec::new(),
            schemas_fetched: false,
        }
    }

    fn collect_label_texts(widget: &gtk::Widget) -> Vec<String> {
        let mut labels = Vec::new();
        collect_label_texts_recursive(widget, &mut labels);
        labels
    }

    fn collect_label_texts_recursive(widget: &gtk::Widget, labels: &mut Vec<String>) {
        if let Ok(label) = widget.clone().downcast::<gtk::Label>() {
            labels.push(label.text().to_string());
        }

        let mut child = widget.first_child();
        while let Some(next) = child {
            collect_label_texts_recursive(&next, labels);
            child = next.next_sibling();
        }
    }

    fn find_choice_widget(widget: &AkhOdbcConnectionEditor, key: &str) -> Option<gtk::DropDown> {
        widget
            .field_widgets()
            .borrow()
            .iter()
            .find_map(|field| match field {
                DialogFieldWidget::Choice { template, widget } if template.key == key => {
                    Some(widget.clone())
                }
                _ => None,
            })
    }

    fn find_text_widget(widget: &AkhOdbcConnectionEditor, key: &str) -> Option<gtk::Entry> {
        widget
            .field_widgets()
            .borrow()
            .iter()
            .find_map(|field| match field {
                DialogFieldWidget::Entry { template, widget } if template.key == key => {
                    Some(widget.clone())
                }
                _ => None,
            })
    }

    /// Verifies the shell builds the boxed-list rows and exposes dynamic rows for the selected driver.
    #[gtk::test]
    fn constructs_odbc_connection_editor_with_dynamic_rows_for_selected_driver() {
        let profile = sample_odbc_profile();
        let widget = sample_editor(&profile);

        assert!(
            widget.editor_list().has_css_class("boxed-list"),
            "The ODBC editor should use a boxed-list layout."
        );
        assert_eq!(
            widget.name_entry().text().to_string(),
            profile.name.as_str(),
            "The name row should be prefilled from the profile."
        );
        assert_eq!(
            widget.description_entry().text().to_string(),
            profile.description.as_deref().unwrap_or_default(),
            "The description row should be prefilled from the profile."
        );
        assert!(
            widget.supports_schemas_check().is_visible(),
            "The schema-support checkbox should be visible for a non-SQLite driver."
        );
        assert!(
            widget.supports_schemas_check().is_active(),
            "The schema-support checkbox should preserve the profile's enabled state."
        );

        let labels = collect_label_texts(widget.dynamic_fields_host().upcast_ref());
        assert!(
            labels.iter().any(|label| label == "Connection Fields"),
            "The dynamic host should build the dynamic fields heading."
        );
        assert!(
            labels.iter().any(|label| label == "Authentication Mode *"),
            "Snowflake connections should render the auth-mode selector."
        );
        assert!(
            labels.iter().any(|label| label == "OAuth Client ID *"),
            "The Snowflake OAuth client credentials rows should be built."
        );
        assert!(
            labels.iter().any(|label| label == "OAuth Client Secret *"),
            "Secret Snowflake credential rows should still be masked and required."
        );

        widget.driver_selector_model().append("SQLite");
        set_driver_selector_to_name(widget.driver_selector(), widget.driver_selector_model(), "SQLite");
        let sqlite_labels = collect_label_texts(widget.dynamic_fields_host().upcast_ref());
        assert!(
            sqlite_labels.iter().any(|label| label == "Database File *"),
            "Switching the driver to SQLite should rebuild the file-path row."
        );
        assert!(
            !sqlite_labels
                .iter()
                .any(|label| label == "Authentication Mode *"),
            "Switching away from Snowflake should remove the Snowflake auth row."
        );
    }

    /// Verifies auth-mode changes rebuild the Snowflake dynamic rows and required-field validation still works.
    #[gtk::test]
    fn rebuilds_snowflake_auth_rows_and_validates_required_fields() {
        let profile = sample_odbc_profile();
        let widget = sample_editor(&profile);

        let auth_mode_selector = find_choice_widget(&widget, "snowflake_authentication_mode")
            .expect("Snowflake auth mode selector should exist.");
        auth_mode_selector.set_selected(1);

        let labels = collect_label_texts(widget.dynamic_fields_host().upcast_ref());
        assert!(
            labels.iter().any(|label| label == "User Name"),
            "External browser mode should rebuild the user-name row."
        );
        assert!(
            !labels.iter().any(|label| label == "OAuth Client ID *"),
            "External browser mode should remove the OAuth client credential rows."
        );

        let create_button = gtk::Button::with_label("Create");
        let updater = build_connection_editor_validation_updater(
            widget.name_entry().clone(),
            widget.field_widgets(),
            create_button.clone(),
        );

        widget.name_entry().set_text("");
        updater();
        assert!(
            !create_button.is_sensitive(),
            "An empty name must keep the create action disabled."
        );

        widget.name_entry().set_text(&profile.name);
        let server_entry =
            find_text_widget(&widget, "server").expect("The Snowflake server field should exist.");
        server_entry.set_text("");
        updater();
        assert!(
            !create_button.is_sensitive(),
            "A blank required field must keep the create action disabled."
        );

        server_entry.set_text("xy12345.snowflakecomputing.com");
        updater();
        assert!(
            create_button.is_sensitive(),
            "Restoring the required field values should re-enable the create action."
        );
    }
}
