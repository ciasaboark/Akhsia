//! Blueprint-backed SQLite connection editor widget for connection management.
//!
//! This module provides a reusable widget that renders the SQLite connection
//! form using a Blueprint template. The widget preserves the existing SQLite
//! file chooser and metadata behavior from `sqlite.rs` while moving the
//! visible layout into a declarative template.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::state::ConnectionProfile;
use crate::ui::blueprint::manage_connections::sqlite_table_list::{
    AkhSqliteTableList, SqliteTableListRowV1,
};
use crate::ui::manage_connections::sqlite::{
    SqliteHeaderSizeStateV1, calculate_sqlite_header_size_state,
    calculate_sqlite_header_size_state_for_path, inspect_database, show_file_picker,
    update_metadata_label,
};
use crate::ui::manage_connections::update_file_path_display;

mod imp {
    use super::*;

    /// Private GTK subclass backing the Blueprint SQLite connection editor widget.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/manage_connections/sqlite_connection_editor/sqlite_connection_editor.blp"
    )]
    pub struct AkhSqliteConnectionEditor {
        #[template_child]
        pub editor_list: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub allow_writes_check: TemplateChild<gtk::CheckButton>,
        #[template_child]
        pub name_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub description_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub driver_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub file_path_display: TemplateChild<gtk::Label>,
        #[template_child]
        pub browse_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub metadata_summary: TemplateChild<gtk::Label>,
        #[template_child]
        pub file_size_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub file_size_spinner: TemplateChild<gtk::Spinner>,
        #[template_child]
        pub file_size_error: TemplateChild<gtk::Label>,
        #[template_child]
        pub tables_host: TemplateChild<gtk::Box>,
        /// Current database file path value.
        pub file_path: Rc<RefCell<String>>,
        /// Staged reusable table list widget for the later editor reuse ticket.
        pub table_list: RefCell<Option<AkhSqliteTableList>>,
        /// Parent window for file picker dialog.
        pub parent_window: RefCell<Option<gtk::Window>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhSqliteConnectionEditor {
        const NAME: &'static str = "AkhSqliteConnectionEditor";
        type Type = super::AkhSqliteConnectionEditor;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhSqliteConnectionEditor {
        fn dispose(&self) {
            // Template children are automatically disposed by GTK
            // Just clear any remaining children
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for AkhSqliteConnectionEditor {}
    impl BoxImpl for AkhSqliteConnectionEditor {}
}

impl Default for AkhSqliteConnectionEditor {
    fn default() -> Self {
        panic!("AkhSqliteConnectionEditor should not be created with Default");
    }
}

glib::wrapper! {
    /// Public wrapper around the Blueprint-backed SQLite connection editor widget.
    pub struct AkhSqliteConnectionEditor(ObjectSubclass<imp::AkhSqliteConnectionEditor>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhSqliteConnectionEditor {
    /// Creates a new SQLite connection editor widget backed by the Blueprint template.
    ///
    /// The widget preserves the existing SQLite file chooser and metadata behavior
    /// from `sqlite.rs` while using a Blueprint template for the visible layout.
    pub(crate) fn new(
        parent_window: &gtk::Window,
        existing_profile: Option<&ConnectionProfile>,
    ) -> Self {
        let obj: AkhSqliteConnectionEditor = glib::Object::new();
        let imp = obj.imp();
        let table_list = AkhSqliteTableList::new(Vec::new(), 0);
        imp.tables_host.append(&table_list);
        imp.table_list.replace(Some(table_list));

        imp.parent_window.replace(Some(parent_window.clone()));

        imp.allow_writes_check.set_active(existing_profile.is_some_and(|profile| profile.allow_writes));

        if let Some(profile) = existing_profile {
            obj.set_name_text(&profile.name);
            obj.set_description_text(profile.description.as_deref().unwrap_or_default());
            if let Some(file_path) = profile
                .fields
                .iter()
                .find(|field| field.key == "database_file")
                .map(|field| field.value.clone())
                .filter(|value| !value.trim().is_empty())
            {
                obj.set_file_path(Some(file_path));
            } else {
                obj.set_header_size_state(calculate_sqlite_header_size_state(profile, false));
            }
        } else {
            imp.file_path_display.set_text("");
            imp.metadata_summary.set_text("");
            obj.set_header_size_state(SqliteHeaderSizeStateV1::Missing);
        }

        {
            let parent_window = imp.parent_window.clone();
            let file_path = imp.file_path.clone();
            let file_path_display = imp.file_path_display.clone();
            let metadata_summary = imp.metadata_summary.clone();
            let table_list = imp.table_list.clone();

            imp.browse_button.connect_clicked(move |_| {
                let parent_window_borrow = parent_window.borrow();
                let Some(window_ref) = parent_window_borrow.as_ref() else {
                    return;
                };

                show_file_picker(
                    window_ref,
                    file_path.clone(),
                    file_path_display.clone(),
                    metadata_summary.clone(),
                    Some(Rc::new({
                        let file_path = file_path.clone();
                        let table_list = table_list.clone();
                        move || {
                            let file_path = file_path.borrow();
                            if let Some(table_list) = table_list.borrow().as_ref() {
                                update_sqlite_table_section(table_list, file_path.as_str());
                            }
                        }
                    })),
                );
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

    #[cfg(test)]
    /// Returns the boxed-list widget for testing.
    pub(crate) fn editor_list(&self) -> &gtk::ListBox {
        &self.imp().editor_list
    }

    #[cfg(test)]
    #[cfg(test)]
    /// Returns the driver label for testing.
    pub(crate) fn driver_value(&self) -> &gtk::Label {
        &self.imp().driver_value
    }

    #[cfg(test)]
    /// Returns the file path display label for testing.
    pub(crate) fn file_path_display(&self) -> &gtk::Label {
        &self.imp().file_path_display
    }

    #[cfg(test)]
    /// Returns the browse button for testing.
    pub(crate) fn browse_button(&self) -> &gtk::Button {
        &self.imp().browse_button
    }

    #[cfg(test)]
    /// Returns the metadata summary label for testing.
    pub(crate) fn metadata_summary(&self) -> &gtk::Label {
        &self.imp().metadata_summary
    }

    #[cfg(test)]
    /// Returns the header file-size label for testing.
    pub(crate) fn file_size_value(&self) -> &gtk::Label {
        &self.imp().file_size_value
    }

    #[cfg(test)]
    /// Returns the header file-size spinner for testing.
    pub(crate) fn file_size_spinner(&self) -> &gtk::Spinner {
        &self.imp().file_size_spinner
    }

    #[cfg(test)]
    /// Returns the header file-size error label for testing.
    pub(crate) fn file_size_error(&self) -> &gtk::Label {
        &self.imp().file_size_error
    }

    #[cfg(test)]
    /// Returns the host box that contains the reusable table list widget.
    pub(crate) fn tables_host(&self) -> &gtk::Box {
        &self.imp().tables_host
    }

    #[cfg(test)]
    /// Returns the staged reusable table list widget for testing.
    pub(crate) fn table_list(&self) -> Option<AkhSqliteTableList> {
        self.imp().table_list.borrow().clone()
    }

    /// Returns the current file path value.
    pub(crate) fn file_path(&self) -> Option<String> {
        let file_path = self.imp().file_path.borrow().clone();
        if file_path.trim().is_empty() {
            None
        } else {
            Some(file_path)
        }
    }

    /// Sets the file path and updates the display.
    pub(crate) fn set_file_path(&self, path: Option<String>) {
        let imp = self.imp();
        let path = path.unwrap_or_default();
        *imp.file_path.borrow_mut() = path.clone();
        if !path.trim().is_empty() {
            let p = path.as_str();
            update_file_path_display(imp.file_path_display.upcast_ref(), p);
            update_metadata_label(imp.metadata_summary.upcast_ref(), p);
            self.set_header_size_state(calculate_sqlite_header_size_state_for_path(p, false));
            if let Some(table_list) = imp.table_list.borrow().as_ref() {
                update_sqlite_table_section(table_list, p);
            }
        } else {
            imp.file_path_display.set_text("");
            imp.metadata_summary.set_text("");
            self.set_header_size_state(SqliteHeaderSizeStateV1::Missing);
            if let Some(table_list) = imp.table_list.borrow().as_ref() {
                table_list.set_rows(Vec::new(), 0);
                table_list.set_error_message(None);
            }
        }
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

/// Updates the reusable SQLite table list widget with the inspected metadata for one database file.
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
    /// New connections must start read-only, while editing preserves an explicit permission.
    /// Keep the control immediately below the database-file picker as specified by the form.
    #[gtk::test]
    fn access_mode_control_defaults_read_only_and_preserves_saved_choice() {
        let parent = gtk::Window::new();
        let editor = AkhSqliteConnectionEditor::new(&parent, None);
        assert_eq!(editor.allow_writes_check().label().as_deref(), Some("Allow writes"));
        assert!(!editor.allow_writes_check().is_active());
        let row = editor.editor_list().row_at_index(4).unwrap();
        assert!(editor.allow_writes_check().is_ancestor(&row));
        let mut profile = sample_sqlite_profile();
        profile.allow_writes = true;
        let editor = AkhSqliteConnectionEditor::new(&parent, Some(&profile));
        assert!(editor.allow_writes_check().is_active());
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
            description: Some(String::from("Profile used to verify initialization")),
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
            .expect("The system clock should be after the Unix epoch.")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "akhsia-sqlite-editor-{pid}-{unique}.sqlite",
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

    #[gtk::test]
    fn constructs_sqlite_connection_editor_with_file_row_and_metadata_summary() {
        // Create a test window for the file picker
        let application = relm4::main_application();
        let test_window = gtk::Window::builder()
            .application(&application)
            .title("Test Window")
            .build();
        let profile = sample_sqlite_profile();

        // Construct the widget
        let widget = AkhSqliteConnectionEditor::new(&test_window, Some(&profile));

        // Verify the widget was created successfully
        // The Blueprint template children are automatically created by GTK
        // We just verify the widget can be instantiated without panicking
        let _ = widget.name_entry();
        let _ = widget.description_entry();
        let _ = widget.editor_list();
        let _ = widget.driver_value();
        let _ = widget.file_path_display();
        let _ = widget.browse_button();
        let _ = widget.metadata_summary();
        let _ = widget.file_size_value();
        let _ = widget.file_size_spinner();
        let _ = widget.file_size_error();
        let _ = widget.tables_host();
        let _ = widget.table_list();

        // Verify initial state
        assert!(
            widget.editor_list().has_css_class("boxed-list"),
            "Connection editor list should use the boxed-list style"
        );
        assert_eq!(
            widget.driver_value().text().to_string(),
            "SQLite",
            "Driver row should display SQLite"
        );
        assert_eq!(
            widget.name_entry().text().to_string(),
            profile.name,
            "The name entry should be populated from the existing profile"
        );
        assert_eq!(
            widget.description_entry().text().to_string(),
            profile.description.as_deref().unwrap_or_default(),
            "The description entry should be populated from the existing profile"
        );
        assert_eq!(
            widget.file_path_display().text().to_string(),
            profile.fields[0].value,
            "Initial file path display should show the profile's SQLite database path"
        );
        assert_eq!(
            widget.file_size_value().text().to_string(),
            human_readable_file_size(
                fs::metadata(profile.fields[0].value.as_str())
                    .expect("The sample SQLite database should still exist.")
                    .len(),
            ),
            "The header size should show the formatted SQLite file size."
        );
        assert!(
            widget.file_size_value().is_visible(),
            "The header size value should be visible in the ready state."
        );
        assert!(
            !widget.file_size_spinner().is_visible(),
            "The header size spinner should be hidden in the ready state."
        );
        assert!(
            !widget.file_size_error().is_visible(),
            "The header size error label should be hidden in the ready state."
        );
        assert!(
            !widget.metadata_summary().text().to_string().is_empty(),
            "Initial metadata summary should be populated for the existing database path"
        );
        assert!(
            widget.tables_host().first_child().is_some(),
            "The editor should embed the reusable SQLite table list widget in the template host"
        );
        assert!(
            widget.table_list().is_some(),
            "The editor should keep a reusable SQLite table list widget available"
        );

        widget.set_header_size_state(SqliteHeaderSizeStateV1::Missing);
        assert_eq!(
            widget.file_size_value().text().to_string(),
            "-",
            "The missing header state should show a dash."
        );
        assert!(
            widget.file_size_value().is_visible(),
            "The missing header state should show the value label."
        );
        assert!(
            !widget.file_size_spinner().is_visible(),
            "The missing header state should hide the spinner."
        );
        assert!(
            !widget.file_size_error().is_visible(),
            "The missing header state should hide the error label."
        );

        widget.set_header_size_state(SqliteHeaderSizeStateV1::Loading);
        assert!(
            widget.file_size_spinner().is_visible(),
            "The loading header state should show the spinner."
        );
        assert!(
            !widget.file_size_value().is_visible(),
            "The loading header state should hide the value label."
        );
        assert!(
            !widget.file_size_error().is_visible(),
            "The loading header state should hide the error label."
        );

        widget.set_header_size_state(SqliteHeaderSizeStateV1::Ready(String::from("2.0 MB")));
        assert_eq!(
            widget.file_size_value().text().to_string(),
            "2.0 MB",
            "The ready header state should show the formatted size text."
        );
        assert!(
            widget.file_size_value().is_visible(),
            "The ready header state should show the value label."
        );
        assert!(
            !widget.file_size_spinner().is_visible(),
            "The ready header state should hide the spinner."
        );
        assert!(
            !widget.file_size_error().is_visible(),
            "The ready header state should hide the error label."
        );

        widget.set_header_size_state(SqliteHeaderSizeStateV1::Error(String::from(
            "Unable to access /tmp/sample.sqlite: permission denied",
        )));
        assert_eq!(
            widget.file_size_error().text().to_string(),
            "Error",
            "The error header state should show the short error label."
        );
        assert_eq!(
            widget.file_size_error().tooltip_text().as_deref(),
            Some("Unable to access /tmp/sample.sqlite: permission denied"),
            "The error header state should expose the full error message in a tooltip."
        );
        assert!(
            widget.file_size_error().has_css_class("error"),
            "The error header state should use the dangerous error styling."
        );
        assert!(
            widget.file_size_error().is_visible(),
            "The error header state should show the error label."
        );
        assert!(
            !widget.file_size_value().is_visible(),
            "The error header state should hide the value label."
        );
        assert!(
            !widget.file_size_spinner().is_visible(),
            "The error header state should hide the spinner."
        );

        let _ = fs::remove_file(profile.fields[0].value.as_str());
    }

    #[gtk::test]
    fn sqlite_connection_editor_can_set_file_path() {
        // Create a test window for the file picker
        let application = relm4::main_application();
        let test_window = gtk::Window::builder()
            .application(&application)
            .title("Test Window")
            .build();

        // Construct the widget
        let widget = AkhSqliteConnectionEditor::new(&test_window, None);

        // Set a file path
        let test_path = "/tmp/test.sqlite";
        widget.set_file_path(Some(test_path.to_string()));

        // Verify the file path was set
        assert_eq!(
            widget.file_path(),
            Some(test_path.to_string()),
            "File path should be set correctly"
        );

        // Verify the display was updated
        assert_eq!(
            widget.file_path_display().text().to_string(),
            test_path,
            "File path display should be updated"
        );

        assert_eq!(
            widget.file_size_error().text().to_string(),
            "Error",
            "Missing SQLite files should set the header size to the error state."
        );
    }
}
