//! Blueprint-backed SQLite connection display widget for connection management.
//!
//! This module provides a reusable read-only widget that renders the SQLite
//! connection summary using a Blueprint template. The widget reuses the
//! SQLite summary helpers from `sqlite.rs` so the manage window can later show
//! the same content without exposing edit controls.

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::state::ConnectionProfile;
use crate::ui::manage_connections::sqlite::{database_file_path, update_metadata_label};
use crate::ui::manage_connections::update_file_path_display;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint SQLite connection display widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/manage_connections/sqlite_connection_display/sqlite_connection_display.blp")]
    pub struct AkhSqliteConnectionDisplay {
        #[template_child]
        pub summary_list: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub name_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub description_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub driver_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub file_path_display: TemplateChild<gtk::Label>,
        #[template_child]
        pub metadata_summary: TemplateChild<gtk::Label>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhSqliteConnectionDisplay {
        const NAME: &'static str = "AkhSqliteConnectionDisplay";
        type Type = super::AkhSqliteConnectionDisplay;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhSqliteConnectionDisplay {
        fn dispose(&self) {
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhSqliteConnectionDisplay {}
    impl BoxImpl for AkhSqliteConnectionDisplay {}
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed SQLite connection display widget.
    pub struct AkhSqliteConnectionDisplay(ObjectSubclass<imp::AkhSqliteConnectionDisplay>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhSqliteConnectionDisplay {
    /// Creates a new SQLite connection display widget backed by the Blueprint template.
    ///
    /// The widget renders the read-only connection summary used by the manage
    /// connections shell without exposing edit controls.
    pub(crate) fn new(profile: &ConnectionProfile) -> Self {
        let obj: AkhSqliteConnectionDisplay = glib::Object::new();
        obj.set_profile(profile);
        obj
    }

    /// Updates the display with the supplied SQLite connection profile.
    pub(crate) fn set_profile(&self, profile: &ConnectionProfile) {
        let imp = self.imp();
        imp.name_value.set_text(&profile.name);
        imp.description_value
            .set_text(profile.description.as_deref().unwrap_or("No description"));
        imp.driver_value.set_text(&profile.driver_name);

        let database_path = database_file_path(profile).unwrap_or_default();
        update_file_path_display(imp.file_path_display.upcast_ref(), &database_path);
        update_metadata_label(imp.metadata_summary.upcast_ref(), &database_path);
    }

    /// Returns the summary list widget for testing.
    pub(crate) fn summary_list(&self) -> &gtk::ListBox {
        &self.imp().summary_list
    }

    /// Returns the connection name label for testing.
    pub(crate) fn name_value(&self) -> &gtk::Label {
        &self.imp().name_value
    }

    /// Returns the connection description label for testing.
    pub(crate) fn description_value(&self) -> &gtk::Label {
        &self.imp().description_value
    }

    /// Returns the driver label for testing.
    pub(crate) fn driver_value(&self) -> &gtk::Label {
        &self.imp().driver_value
    }

    /// Returns the database-file display label for testing.
    pub(crate) fn file_path_display(&self) -> &gtk::Label {
        &self.imp().file_path_display
    }

    /// Returns the database metadata summary label for testing.
    pub(crate) fn metadata_summary(&self) -> &gtk::Label {
        &self.imp().metadata_summary
    }
}

fn widget_contains_edit_control(widget: &gtk::Widget) -> bool {
    if widget.is::<gtk::Entry>()
        || widget.is::<gtk::Button>()
        || widget.is::<gtk::ComboBox>()
        || widget.is::<gtk::ComboBoxText>()
    {
        return true;
    }

    let mut child = widget.first_child();
    while let Some(next) = child {
        if widget_contains_edit_control(&next) {
            return true;
        }
        child = next.next_sibling();
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};
    use rusqlite::Connection;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_sqlite_profile() -> ConnectionProfile {
        let database_path = temp_sqlite_database_path();
        create_sample_sqlite_database(&database_path);

        ConnectionProfile {
            id: 42,
            name: String::from("Sample SQLite"),
            description: Some(String::from("Profile used to verify the display widget")),
            connection_type: ConnectionType::Sqlite,
            driver_name: String::from("SQLite"),
            fields: vec![ConnectionFieldValue {
                key: String::from("database_file"),
                label: String::from("Database File"),
                value: database_path.to_string_lossy().into_owned(),
                required: true,
                mask_in_ui: false,
                exclude_from_export: false,
            }],
            supports_schemas: false,
            schemas: Vec::new(),
            schemas_fetched: false,
        }
    }

    fn temp_sqlite_database_path() -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("System clock should be after the Unix epoch.")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "akhsia-sqlite-display-{pid}-{unique}.sqlite",
            pid = std::process::id(),
        ))
    }

    fn create_sample_sqlite_database(path: &std::path::Path) {
        let connection = Connection::open(path)
            .expect("The temporary SQLite database should be created successfully.");
        connection
            .execute(
                "CREATE TABLE sample_rows (id INTEGER PRIMARY KEY, name TEXT NOT NULL)",
                [],
            )
            .expect("The sample SQLite database should accept the test schema.");
        connection
            .execute("INSERT INTO sample_rows (name) VALUES ('one')", [])
            .expect("The sample SQLite database should accept the first row.");
        connection
            .execute("INSERT INTO sample_rows (name) VALUES ('two')", [])
            .expect("The sample SQLite database should accept the second row.");
    }

    /// Verifies the display widget renders the read-only summary rows and no edit controls.
    #[gtk::test]
    fn constructs_sqlite_connection_display_with_read_only_summary_rows() {
        let profile = sample_sqlite_profile();
        let widget = AkhSqliteConnectionDisplay::new(&profile);

        assert!(
            widget.summary_list().has_css_class("boxed-list"),
            "The SQLite display should use a boxed-list layout."
        );
        assert_eq!(
            widget.name_value().text().to_string(),
            profile.name.as_str(),
            "The name row should show the profile name."
        );
        assert_eq!(
            widget.description_value().text().to_string(),
            profile.description.as_deref().unwrap_or("No description"),
            "The description row should show the profile description."
        );
        assert_eq!(
            widget.driver_value().text().to_string(),
            profile.driver_name.as_str(),
            "The driver row should show the SQLite driver label."
        );
        assert!(
            widget.file_path_display().text().to_string() == profile.fields[0].value,
            "The file path row should show the SQLite database file path."
        );
        assert!(
            widget.metadata_summary().text().to_string().contains("File size:"),
            "The metadata summary should show SQLite file inspection text."
        );
        assert!(
            widget.metadata_summary().text().to_string().contains("Tables:"),
            "The metadata summary should include the discovered table section."
        );
        assert!(
            !widget_contains_edit_control(widget.upcast_ref()),
            "The display widget should not contain editable entry or button controls."
        );

        let _ = fs::remove_file(profile.fields[0].value.as_str());
    }
}
