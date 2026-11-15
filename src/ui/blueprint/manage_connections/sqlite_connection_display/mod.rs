//! Blueprint-backed SQLite connection display widget for connection management.
//!
//! This module provides a reusable read-only widget that renders the SQLite
//! connection summary using a Blueprint template. The widget reuses the
//! SQLite summary helpers from `sqlite.rs` and the extracted SQLite table-list
//! widget so the manage window can later show the same content without exposing
//! edit controls.

use std::cell::RefCell;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::state::ConnectionProfile;
use crate::ui::blueprint::manage_connections::sqlite_table_list::{
    AkhSqliteTableList, SqliteTableListRowV1,
};
use crate::ui::manage_connections::sqlite::{
    SqliteHeaderSizeStateV1, calculate_sqlite_header_size_state, database_file_path,
    inspect_database,
};
use crate::ui::manage_connections::update_file_path_display;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint SQLite connection display widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/manage_connections/sqlite_connection_display/sqlite_connection_display.blp"
    )]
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
        pub access_mode_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub file_path_display: TemplateChild<gtk::Label>,
        #[template_child]
        pub file_size_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub file_size_spinner: TemplateChild<gtk::Spinner>,
        #[template_child]
        pub file_size_error: TemplateChild<gtk::Label>,
        #[template_child]
        pub tables_host: TemplateChild<gtk::Box>,
        pub table_list: RefCell<Option<AkhSqliteTableList>>,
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
        let table_list = AkhSqliteTableList::new(Vec::new(), 0);
        obj.imp().tables_host.append(&table_list);
        obj.imp().table_list.replace(Some(table_list));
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
        crate::ui::manage_connections::set_access_mode_label(&imp.access_mode_value, profile);

        let database_path = database_file_path(profile).unwrap_or_default();
        update_file_path_display(imp.file_path_display.upcast_ref(), &database_path);
        self.set_header_size_state(calculate_sqlite_header_size_state(profile, false));
        if let Some(table_list) = imp.table_list.borrow().as_ref() {
            update_sqlite_table_section(table_list, &database_path);
        }
    }

    #[cfg(test)]
    /// Returns the summary list widget for testing.
    pub(crate) fn summary_list(&self) -> &gtk::ListBox {
        &self.imp().summary_list
    }

    #[cfg(test)]
    /// Returns the connection name label for testing.
    pub(crate) fn name_value(&self) -> &gtk::Label {
        &self.imp().name_value
    }

    #[cfg(test)]
    /// Returns the connection description label for testing.
    pub(crate) fn description_value(&self) -> &gtk::Label {
        &self.imp().description_value
    }

    #[cfg(test)]
    /// Returns the driver label for testing.
    pub(crate) fn driver_value(&self) -> &gtk::Label {
        &self.imp().driver_value
    }

    #[cfg(test)]
    /// Returns the database-file display label for testing.
    pub(crate) fn file_path_display(&self) -> &gtk::Label {
        &self.imp().file_path_display
    }

    #[cfg(test)]
    /// Returns the file size label for testing.
    pub(crate) fn file_size_value(&self) -> &gtk::Label {
        &self.imp().file_size_value
    }

    #[cfg(test)]
    /// Returns the file size spinner for testing.
    pub(crate) fn file_size_spinner(&self) -> &gtk::Spinner {
        &self.imp().file_size_spinner
    }

    #[cfg(test)]
    /// Returns the file size error label for testing.
    pub(crate) fn file_size_error(&self) -> &gtk::Label {
        &self.imp().file_size_error
    }

    #[cfg(test)]
    /// Returns the reusable SQLite table list widget for testing.
    pub(crate) fn table_list(&self) -> Option<AkhSqliteTableList> {
        self.imp().table_list.borrow().clone()
    }

    #[cfg(test)]
    /// Returns the host box that contains the reusable table list widget.
    pub(crate) fn tables_host(&self) -> &gtk::Box {
        &self.imp().tables_host
    }

    /// Sets the header size widgets to the requested state.
    pub(crate) fn set_header_size_state(&self, state: SqliteHeaderSizeStateV1) {
        let imp = self.imp();
        imp.file_size_value.set_visible(false);
        imp.file_size_spinner.set_visible(false);
        imp.file_size_spinner.stop();
        imp.file_size_error.set_visible(false);
        imp.file_size_error.set_tooltip_text(None::<&str>);
        imp.file_size_error.set_text("");
        imp.file_size_error.remove_css_class("error");

        match state {
            SqliteHeaderSizeStateV1::Missing => {
                imp.file_size_value.set_text("-");
                imp.file_size_value.set_visible(true);
            }
            SqliteHeaderSizeStateV1::Loading => {
                imp.file_size_spinner.set_visible(true);
                imp.file_size_spinner.start();
            }
            SqliteHeaderSizeStateV1::Ready(text) => {
                imp.file_size_value.set_text(&text);
                imp.file_size_value.set_visible(true);
            }
            SqliteHeaderSizeStateV1::Error(message) => {
                imp.file_size_error.set_text("Error");
                imp.file_size_error.set_tooltip_text(Some(message.as_str()));
                imp.file_size_error.add_css_class("error");
                imp.file_size_error.set_visible(true);
            }
        }
    }
}

#[cfg(test)]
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

/// Updates the SQLite top summary table section without touching the header state.
fn update_sqlite_table_section(table_list: &AkhSqliteTableList, database_path: &str) {
    if database_path.trim().is_empty() {
        table_list.set_rows(Vec::new(), 0);
        table_list.set_error_message(None);
        return;
    }

    match inspect_database(database_path) {
        Ok(summary) => {
            let rows = summary
                .sampled_tables
                .iter()
                .map(SqliteTableListRowV1::from)
                .collect::<Vec<_>>();
            table_list.set_rows(rows, summary.total_table_count);
            table_list.set_error_message(None);
        }
        Err(error) => {
            table_list.set_rows(Vec::new(), 0);
            table_list.set_error_message(Some(&error));
        }
    }
}

#[cfg(test)]
mod tests {
    /// The summary must tell the user which mode the saved connection requests, and updating
    /// a displayed profile must refresh that mode rather than leave an obsolete label.
    #[gtk::test]
    fn access_mode_summary_refreshes_with_profile() {
        let mut profile = sample_sqlite_profile();
        let display = AkhSqliteConnectionDisplay::new(&profile);
        assert_eq!(display.imp().access_mode_value.text(), "Read Only");
        profile.allow_writes = true;
        display.set_profile(&profile);
        assert_eq!(display.imp().access_mode_value.text(), "Allow writes");
        assert!(display.imp().access_mode_value.has_css_class("error"));
        // Reusing the details pane must clear the danger color after writes are disabled.
        profile.allow_writes = false;
        display.set_profile(&profile);
        assert!(!display.imp().access_mode_value.has_css_class("error"));
        let row = display.summary_list().row_at_index(4).unwrap();
        assert!(display.imp().access_mode_value.is_ancestor(&row));
    }

    use super::*;
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};
    use crate::ui::manage_connections::sqlite::human_readable_file_size;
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
            allow_writes: false,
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
    fn constructs_sqlite_connection_display_with_read_only_summary_and_table_grid() {
        let profile = sample_sqlite_profile();
        let widget = AkhSqliteConnectionDisplay::new(&profile);
        let summary = inspect_database(profile.fields[0].value.as_str())
            .expect("The sample SQLite database should be inspectable.");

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
            widget.file_size_value().text().as_str()
                == human_readable_file_size(summary.file_size_bytes),
            "The file size row should show the inspected SQLite file size."
        );
        assert!(
            widget.file_size_value().is_visible(),
            "The file size value should be visible in the ready state."
        );
        assert!(
            !widget.file_size_spinner().is_visible(),
            "The spinner should be hidden in the ready state."
        );
        assert!(
            !widget.file_size_error().is_visible(),
            "The error label should be hidden in the ready state."
        );
        let table_list = widget
            .table_list()
            .expect("The SQLite display should create a reusable table list widget.");
        assert!(
            widget.tables_host().first_child().is_some(),
            "The SQLite display should embed the reusable table list widget in the template host."
        );
        assert!(
            table_list.heading_label().text().to_string() == "Tables",
            "The extracted widget should carry the table list heading."
        );
        assert_eq!(
            table_list.rows(),
            summary
                .sampled_tables
                .iter()
                .map(SqliteTableListRowV1::from)
                .collect::<Vec<_>>(),
            "The display should hand the sampled SQLite rows to the reusable table list widget."
        );
        assert!(
            table_list.shows_size_column()
                == summary
                    .sampled_tables
                    .iter()
                    .any(|table| table.table_size_bytes.is_some()),
            "The table list widget should reflect whether the sampled tables carry size data."
        );
        assert!(
            !widget_contains_edit_control(widget.upcast_ref()),
            "The display widget should not contain editable entry or button controls."
        );

        widget.set_header_size_state(SqliteHeaderSizeStateV1::Missing);
        assert_eq!(
            widget.file_size_value().text().to_string(),
            "-",
            "The missing state should show a dash."
        );
        assert!(
            widget.file_size_value().is_visible(),
            "The missing state should show the value label."
        );
        assert!(
            !widget.file_size_spinner().is_visible(),
            "The missing state should hide the spinner."
        );
        assert!(
            !widget.file_size_error().is_visible(),
            "The missing state should hide the error label."
        );

        widget.set_header_size_state(SqliteHeaderSizeStateV1::Loading);
        assert!(
            widget.file_size_spinner().is_visible(),
            "The loading state should show the spinner."
        );
        assert!(
            !widget.file_size_value().is_visible(),
            "The loading state should hide the value label."
        );
        assert!(
            !widget.file_size_error().is_visible(),
            "The loading state should hide the error label."
        );

        widget.set_header_size_state(SqliteHeaderSizeStateV1::Ready(String::from("2.0 MB")));
        assert_eq!(
            widget.file_size_value().text().to_string(),
            "2.0 MB",
            "The ready state should show the formatted size text."
        );
        assert!(
            widget.file_size_value().is_visible(),
            "The ready state should show the value label."
        );
        assert!(
            !widget.file_size_spinner().is_visible(),
            "The ready state should hide the spinner."
        );
        assert!(
            !widget.file_size_error().is_visible(),
            "The ready state should hide the error label."
        );

        widget.set_header_size_state(SqliteHeaderSizeStateV1::Error(String::from(
            "Unable to access /tmp/sample.sqlite: permission denied",
        )));
        assert_eq!(
            widget.file_size_error().text().to_string(),
            "Error",
            "The error state should show the short error label."
        );
        assert_eq!(
            widget.file_size_error().tooltip_text().as_deref(),
            Some("Unable to access /tmp/sample.sqlite: permission denied"),
            "The error state should expose the full error message in a tooltip."
        );
        assert!(
            widget.file_size_error().has_css_class("error"),
            "The error state should use the dangerous error styling."
        );
        assert!(
            widget.file_size_error().is_visible(),
            "The error state should show the error label."
        );
        assert!(
            !widget.file_size_value().is_visible(),
            "The error state should hide the value label."
        );
        assert!(
            !widget.file_size_spinner().is_visible(),
            "The error state should hide the spinner."
        );

        let _ = fs::remove_file(profile.fields[0].value.as_str());
    }
}
