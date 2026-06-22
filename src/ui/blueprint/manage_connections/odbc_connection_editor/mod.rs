//! Blueprint-backed ODBC connection editor widget for connection management.
//!
//! This module provides a reusable widget that renders the ODBC connection
//! shell using a Blueprint template. The widget preserves the current static
//! editor controls while leaving dynamic field generation to the follow-up
//! ticket.

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::state::ConnectionProfile;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint ODBC connection editor widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/manage_connections/odbc_connection_editor/odbc_connection_editor.blp")]
    pub struct AkhOdbcConnectionEditor {
        #[template_child]
        pub editor_list: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub driver_selector: TemplateChild<gtk::ComboBox>,
        #[template_child]
        pub name_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub description_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub supports_schemas_check: TemplateChild<gtk::CheckButton>,
        #[template_child]
        pub dynamic_fields_host: TemplateChild<gtk::Box>,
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
    /// while leaving dynamic field generation to the next ticket.
    pub(crate) fn new(existing_profile: Option<&ConnectionProfile>) -> Self {
        let obj: AkhOdbcConnectionEditor = glib::Object::new();
        let imp = obj.imp();

        configure_driver_selector(imp.driver_selector.upcast_ref());
        populate_driver_selector(imp.driver_selector.upcast_ref());

        if let Some(profile) = existing_profile {
            obj.set_name_text(&profile.name);
            obj.set_description_text(profile.description.as_deref().unwrap_or_default());
            set_driver_selector_to_name(imp.driver_selector.upcast_ref(), &profile.driver_name);
            obj.set_supports_schemas_visible_and_active(
                !is_sqlite_driver(&profile.driver_name),
                profile.supports_schemas,
            );
        } else {
            obj.set_supports_schemas_visible_and_active(false, false);
        }

        {
            let driver_selector = imp.driver_selector.clone();
            let supports_schemas_check = imp.supports_schemas_check.clone();
            imp.driver_selector.connect_changed(move |_| {
                let driver_name = selected_driver_name(driver_selector.upcast_ref());
                let schema_capable = driver_is_known_schema_capable(&driver_name);
                let is_sqlite = is_sqlite_driver(&driver_name);
                supports_schemas_check.set_visible(!is_sqlite);
                supports_schemas_check.set_active(!is_sqlite && schema_capable);
            });
        }

        obj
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

    /// Returns the boxed-list widget for testing.
    pub(crate) fn editor_list(&self) -> &gtk::ListBox {
        &self.imp().editor_list
    }

    /// Returns the driver selector for testing.
    pub(crate) fn driver_selector(&self) -> &gtk::ComboBox {
        &self.imp().driver_selector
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

    /// Returns the dynamic field host container for testing.
    pub(crate) fn dynamic_fields_host(&self) -> &gtk::Box {
        &self.imp().dynamic_fields_host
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

/// Configures the custom driver selector used by the connection editor.
fn configure_driver_selector(selector: &gtk::ComboBox) {
    let model = gtk::ListStore::new(&[String::static_type(), bool::static_type()]);
    selector.set_model(Some(&model));
    let renderer = gtk::CellRendererText::new();

    selector.pack_start(&renderer, true);
    selector.add_attribute(&renderer, "text", DRIVER_MODEL_NAME_COLUMN as i32);
    selector.set_row_separator_func(|model: &gtk::TreeModel, iter: &gtk::TreeIter| {
        model.get::<bool>(iter, DRIVER_MODEL_IS_SEPARATOR_COLUMN as i32)
    });
}

/// Returns the list-store model backing the custom driver selector.
fn driver_selector_model(selector: &gtk::ComboBox) -> gtk::ListStore {
    selector
        .model()
        .and_then(|model| model.downcast::<gtk::ListStore>().ok())
        .expect("Driver selector should always be backed by a gtk::ListStore.")
}

/// Appends one visible driver row or separator row to the selector model.
fn append_driver_row(model: &gtk::ListStore, driver_name: &str, is_separator: bool) {
    let iter = model.append();
    model.set(
        &iter,
        &[
            (DRIVER_MODEL_NAME_COLUMN, &driver_name),
            (DRIVER_MODEL_IS_SEPARATOR_COLUMN, &is_separator),
        ],
    );
}

/// Populates the driver selector with the built-in SQLite row and any installed ODBC drivers.
fn populate_driver_selector(selector: &gtk::ComboBox) {
    let model = driver_selector_model(selector);
    model.clear();
    append_driver_row(&model, SQLITE_DRIVER_NAME, false);

    let drivers = installed_odbc_drivers();
    if !drivers.is_empty() {
        append_driver_row(&model, "", true);
        for driver in drivers {
            append_driver_row(&model, &driver, false);
        }
    }

    selector.set_active(Some(0));
}

/// Ensures the given driver name exists in the selector model, even if the local ODBC driver manager did not report it.
fn ensure_driver_name_present(selector: &gtk::ComboBox, driver_name: &str) {
    if driver_name.trim().is_empty() || is_sqlite_driver(driver_name) {
        return;
    }

    let model = driver_selector_model(selector);
    let mut found = false;
    if let Some(iter) = model.iter_first() {
        loop {
            let is_separator: bool = model.get(&iter, DRIVER_MODEL_IS_SEPARATOR_COLUMN as i32);
            let candidate: String = model.get(&iter, DRIVER_MODEL_NAME_COLUMN as i32);
            if !is_separator && candidate == driver_name {
                found = true;
                break;
            }

            if !model.iter_next(&iter) {
                break;
            }
        }
    }

    if !found {
        append_driver_row(&model, "", true);
        append_driver_row(&model, driver_name, false);
    }
}

/// Selects the given driver name in the combo box when that driver is available.
fn set_driver_selector_to_name(selector: &gtk::ComboBox, driver_name: &str) {
    ensure_driver_name_present(selector, driver_name);

    let model = driver_selector_model(selector);
    if let Some(iter) = model.iter_first() {
        loop {
            let is_separator: bool = model.get(&iter, DRIVER_MODEL_IS_SEPARATOR_COLUMN as i32);
            let candidate: String = model.get(&iter, DRIVER_MODEL_NAME_COLUMN as i32);
            if !is_separator && candidate == driver_name {
                selector.set_active_iter(Some(&iter));
                return;
            }

            if !model.iter_next(&iter) {
                break;
            }
        }
    }

    selector.set_active(Some(0));
}

/// Returns the currently selected driver name.
fn selected_driver_name(selector: &gtk::ComboBox) -> String {
    selector
        .active_iter()
        .and_then(|iter| {
            let model = selector.model()?;
            Some(model.get::<String>(&iter, DRIVER_MODEL_NAME_COLUMN as i32))
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| String::from(SQLITE_DRIVER_NAME))
}

/// Queries the installed ODBC driver list from the driver manager.
fn installed_odbc_drivers() -> Vec<String> {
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

/// Model column index containing the displayed driver name.
const DRIVER_MODEL_NAME_COLUMN: u32 = 0;
/// Model column index containing the separator marker flag.
const DRIVER_MODEL_IS_SEPARATOR_COLUMN: u32 = 1;
/// Human-readable driver label used for the built-in SQLite connection type.
const SQLITE_DRIVER_NAME: &str = "SQLite";

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_odbc_profile() -> ConnectionProfile {
        ConnectionProfile {
            id: 7,
            name: String::from("Warehouse"),
            description: Some(String::from("Snowflake connection")),
            connection_type: crate::state::ConnectionType::Odbc,
            driver_name: String::from("SnowflakeDSIIDriver"),
            fields: Vec::new(),
            supports_schemas: true,
            schemas: Vec::new(),
            schemas_fetched: false,
        }
    }

    /// Verifies the shell builds the boxed-list rows and exposes the dynamic host.
    #[gtk::test]
    fn constructs_odbc_connection_editor_with_static_rows_and_dynamic_host() {
        let profile = sample_odbc_profile();
        let widget = AkhOdbcConnectionEditor::new(Some(&profile));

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
        assert_eq!(
            widget.driver_selector().active_iter().is_some(),
            true,
            "The driver selector should have an active row."
        );
        assert!(
            widget.supports_schemas_check().is_visible(),
            "The schema-support checkbox should be visible for a non-SQLite driver."
        );
        assert!(
            widget.supports_schemas_check().is_active(),
            "The schema-support checkbox should preserve the profile's enabled state."
        );
        assert!(
            widget.dynamic_fields_host().first_child().is_none(),
            "The dynamic field host should start empty in the shell ticket."
        );
    }
}
