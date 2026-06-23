//! Blueprint-backed SQLite connection display widget for connection management.
//!
//! This module provides a reusable read-only widget that renders the SQLite
//! connection summary using a Blueprint template. The widget reuses the
//! SQLite summary helpers from `sqlite.rs` so the manage window can later show
//! the same content without exposing edit controls.

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::state::ConnectionProfile;
use crate::ui::manage_connections::sqlite::{
    database_file_path, human_readable_file_size, human_readable_row_count, inspect_database,
};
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
        pub file_size_value: TemplateChild<gtk::Label>,
        #[template_child]
        pub tables_summary: TemplateChild<gtk::Label>,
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
        update_sqlite_summary_sections(
            imp.file_size_value.upcast_ref(),
            imp.tables_summary.upcast_ref(),
            &database_path,
        );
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

    /// Returns the file size label for testing.
    pub(crate) fn file_size_value(&self) -> &gtk::Label {
        &self.imp().file_size_value
    }

    /// Returns the tables summary label for testing.
    pub(crate) fn tables_summary(&self) -> &gtk::Label {
        &self.imp().tables_summary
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

/// Updates the SQLite top summary file size and tables sections.
fn update_sqlite_summary_sections(
    file_size_value: &gtk::Label,
    tables_summary: &gtk::Label,
    database_path: &str,
) {
    if database_path.trim().is_empty() {
        file_size_value.set_text("-");
        tables_summary.set_text("");
        tables_summary.remove_css_class("error");
        return;
    }

    match inspect_database(database_path) {
        Ok(summary) => {
            file_size_value.set_text(&human_readable_file_size(summary.file_size_bytes));
            tables_summary.set_text(&format_tables_section(&summary));
            tables_summary.remove_css_class("error");
        }
        Err(error) => {
            file_size_value.set_text("-");
            tables_summary.set_text(&error);
            tables_summary.add_css_class("error");
        }
    }
}

/// Formats the sampled tables into an aligned text table for the summary label.
fn format_tables_section(summary: &crate::ui::manage_connections::sqlite::SqliteDatabaseSummary) -> String {
    if summary.sampled_tables.is_empty() {
        return String::from("No user tables.");
    }

    let show_size = summary
        .sampled_tables
        .iter()
        .any(|table| table.table_size_bytes.is_some());

    let table_width = summary
        .sampled_tables
        .iter()
        .map(|table| table.name.chars().count())
        .chain(std::iter::once("Table".chars().count()))
        .max()
        .unwrap_or("Table".chars().count());
    let row_count_width = summary
        .sampled_tables
        .iter()
        .map(|table| human_readable_row_count(table.row_count).chars().count())
        .chain(std::iter::once("Row Count".chars().count()))
        .max()
        .unwrap_or("Row Count".chars().count());

    let mut lines = Vec::new();
    if show_size {
        let size_width = summary
            .sampled_tables
            .iter()
            .map(|table| {
                table
                    .table_size_bytes
                    .map(human_readable_file_size)
                    .unwrap_or_else(|| "-".to_string())
                    .chars()
                    .count()
            })
            .chain(std::iter::once("Size".chars().count()))
            .max()
            .unwrap_or("Size".chars().count());
        lines.push(format!(
            "{:<table_width$}  {:>row_count_width$}  {:>size_width$}",
            "Table",
            "Row Count",
            "Size",
        ));
        for table in &summary.sampled_tables {
            let row_count = human_readable_row_count(table.row_count);
            let size = table
                .table_size_bytes
                .map(human_readable_file_size)
                .unwrap_or_else(|| String::from("-"));
            lines.push(format!(
                "{:<table_width$}  {:>row_count_width$}  {:>size_width$}",
                table.name,
                row_count,
                size,
            ));
        }
    } else {
        lines.push(format!(
            "{:<table_width$}  {:>row_count_width$}",
            "Table",
            "Row Count",
        ));
        for table in &summary.sampled_tables {
            let row_count = human_readable_row_count(table.row_count);
            lines.push(format!(
                "{:<table_width$}  {:>row_count_width$}",
                table.name,
                row_count,
            ));
        }
    }

    if summary.total_table_count > summary.sampled_tables.len() {
        lines.push(format!(
            "+ {} more.",
            summary.total_table_count - summary.sampled_tables.len()
        ));
    }

    lines.join("\n")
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
            widget.tables_summary().text().to_string().contains("Table"),
            "The tables summary should include a table header."
        );
        assert!(
            widget.tables_summary().text().to_string().contains("Row Count"),
            "The tables summary should include a row-count header."
        );
        if summary.sampled_tables.iter().any(|table| table.table_size_bytes.is_some()) {
            assert!(
                widget.tables_summary().text().to_string().contains("Size"),
                "The tables summary should include the size column when dbstat is available."
            );
        } else {
            assert!(
                !widget.tables_summary().text().to_string().contains("Size"),
                "The tables summary should fall back to two columns when dbstat is unavailable."
            );
        }
        for table in &summary.sampled_tables {
            assert!(
                widget.tables_summary().text().to_string().contains(&table.name),
                "The tables summary should list each sampled table name."
            );
            assert!(
                widget
                    .tables_summary()
                    .text()
                    .to_string()
                    .contains(&human_readable_row_count(table.row_count)),
                "The tables summary should show each sampled table row count."
            );
            if let Some(table_size_bytes) = table.table_size_bytes {
                assert!(
                    widget
                        .tables_summary()
                        .text()
                        .to_string()
                        .contains(&human_readable_file_size(table_size_bytes)),
                    "The tables summary should show the physical table size when dbstat is available."
                );
            }
        }
        assert!(
            !widget_contains_edit_control(widget.upcast_ref()),
            "The display widget should not contain editable entry or button controls."
        );

        let _ = fs::remove_file(profile.fields[0].value.as_str());
    }
}
