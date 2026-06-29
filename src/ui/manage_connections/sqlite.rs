use std::cell::RefCell;
use std::cmp::Ordering;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;
use rusqlite::{Connection, OpenFlags};

use super::{
    ConnectionFieldKind, ConnectionFieldTemplate, DialogFieldWidget,
    should_exclude_connection_field_from_export, update_file_path_display,
};
use crate::state::ConnectionProfile;

/// Maximum number of SQLite tables to sample for the connection summaries.
const SQLITE_TABLE_SAMPLE_LIMIT: usize = 10;

/// Stores the sampled SQLite metadata shown in connection editor and detail views.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SqliteDatabaseSummary {
    /// File size in bytes taken from the local filesystem.
    pub(crate) file_size_bytes: u64,
    /// Naturally sorted sample of user tables shown to the user.
    pub(crate) sampled_tables: Vec<SqliteTableSummary>,
    /// Total number of user tables in the database.
    pub(crate) total_table_count: usize,
}

/// Describes the header size state shared by the SQLite display and editor widgets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SqliteHeaderSizeStateV1 {
    /// No database file has been selected yet.
    Missing,
    /// The header size is being calculated.
    Loading,
    /// The file size is available and ready for display.
    Ready(String),
    /// The file size calculation failed.
    Error(String),
}

/// Stores one sampled SQLite table entry for summary rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SqliteTableSummary {
    /// User-visible table name.
    pub(crate) name: String,
    /// Exact row count for the sampled table.
    pub(crate) row_count: i64,
    /// Physical table size in bytes when `dbstat` is available.
    pub(crate) table_size_bytes: Option<u64>,
}

/// Returns whether the selected driver name should use the built-in SQLite path.
pub(super) fn is_sqlite_driver(driver_name: &str) -> bool {
    driver_name.to_ascii_lowercase().contains("sqlite")
}

/// Creates the SQLite database-file field template used by the editor.
pub(super) fn file_path_field_template(
    key: &str,
    label: &str,
    required: bool,
) -> ConnectionFieldTemplate {
    let exclude_from_export = should_exclude_connection_field_from_export(key);
    ConnectionFieldTemplate {
        key: key.to_string(),
        label: label.to_string(),
        required,
        mask_in_ui: false,
        exclude_from_export,
        kind: ConnectionFieldKind::FilePath,
    }
}

/// Attaches the SQLite file chooser row and validation summary to the editor grid.
pub(super) fn attach_file_path_editor_row(
    parent: &gtk::Window,
    grid: &gtk::Grid,
    row_index: i32,
    template: ConnectionFieldTemplate,
    previous_values: &std::collections::HashMap<String, String>,
    field_widgets: &Rc<RefCell<Vec<DialogFieldWidget>>>,
    on_changed: Option<Rc<dyn Fn()>>,
) {
    let value = Rc::new(RefCell::new(
        previous_values
            .get(template.key())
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
        let parent = parent.clone();
        let display = display.clone();
        let metadata = metadata.clone();
        let value = value.clone();
        let on_changed = on_changed.clone();
        browse_button.connect_clicked(move |_| {
            show_file_picker(
                &parent,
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

/// Builds the SQLite detail section shown in the read-only connection inspector.
pub(super) fn build_detail_section(profile: &ConnectionProfile) -> Option<gtk::Box> {
    let database_path = database_file_path(profile)?;

    let section = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let heading = gtk::Label::new(Some("Database Details"));
    heading.add_css_class("title-4");
    heading.set_xalign(0.0);
    section.append(&heading);

    let summary = gtk::Label::new(None);
    summary.set_xalign(0.0);
    summary.set_wrap(true);
    summary.set_selectable(true);
    update_metadata_label(&summary, &database_path);
    section.append(&summary);

    Some(section)
}

/// Returns the configured SQLite database-file path, if one exists.
pub(crate) fn database_file_path(profile: &ConnectionProfile) -> Option<String> {
    profile
        .fields
        .iter()
        .find(|field| field.key == "database_file")
        .map(|field| field.value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Calculates the header size state for a profile without touching the table list logic.
pub(crate) fn calculate_sqlite_header_size_state(
    profile: &ConnectionProfile,
    loading: bool,
) -> SqliteHeaderSizeStateV1 {
    let database_path = database_file_path(profile).unwrap_or_default();
    calculate_sqlite_header_size_state_for_path(&database_path, loading)
}

/// Calculates the header size state from a database-file path.
pub(crate) fn calculate_sqlite_header_size_state_for_path(
    database_path: &str,
    loading: bool,
) -> SqliteHeaderSizeStateV1 {
    if database_path.trim().is_empty() {
        return SqliteHeaderSizeStateV1::Missing;
    }

    if loading {
        return SqliteHeaderSizeStateV1::Loading;
    }

    match fs::metadata(database_path) {
        Ok(metadata) if metadata.is_file() => {
            SqliteHeaderSizeStateV1::Ready(human_readable_file_size(metadata.len()))
        }
        Ok(_) => SqliteHeaderSizeStateV1::Error(format!("{database_path} is not a file.")),
        Err(error) => {
            SqliteHeaderSizeStateV1::Error(format!("Unable to access {database_path}: {error}"))
        }
    }
}

/// Refreshes the SQLite validation and metadata text shown below a selected path.
pub fn update_metadata_label(label: &gtk::Label, database_path: &str) {
    label.remove_css_class("error");
    label.remove_css_class("dim-label");

    if database_path.trim().is_empty() {
        label.set_text("");
        return;
    }

    match inspect_database(database_path) {
        Ok(summary) => label.set_text(&format_summary(&summary)),
        Err(error) => {
            label.set_text(&error);
            label.add_css_class("error");
        }
    }
}

/// Builds the SQLite-specific database file filter shown by the browse dialog.
pub fn database_file_filter() -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("SQLite Databases"));
    for pattern in ["*.db", "*.sqlite", "*.sqlite3", "*.db3", "*.s3db"] {
        filter.add_pattern(pattern);
    }
    filter
}

/// Opens the SQLite file chooser and stores the selected path back into the field state.
pub fn show_file_picker(
    parent: &gtk::Window,
    value: Rc<RefCell<String>>,
    display: gtk::Label,
    metadata: gtk::Label,
    on_changed: Option<Rc<dyn Fn()>>,
) {
    let dialog = gtk::FileChooserDialog::builder()
        .title("Select SQLite Database")
        .transient_for(parent)
        .modal(true)
        .action(gtk::FileChooserAction::Open)
        .build();
    dialog.add_button("Cancel", gtk::ResponseType::Cancel);
    dialog.add_button("Open", gtk::ResponseType::Accept);
    dialog.set_default_response(gtk::ResponseType::Accept);

    let sqlite_filter = database_file_filter();
    let all_files = super::all_files_filter();
    dialog.add_filter(&sqlite_filter);
    dialog.add_filter(&all_files);
    dialog.set_filter(&sqlite_filter);

    if !value.borrow().trim().is_empty() {
        let existing_path = std::path::PathBuf::from(value.borrow().as_str());
        let file = gtk::gio::File::for_path(existing_path);
        let _ = dialog.set_file(&file);
    }

    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = dialog.file()
            && let Some(path) = file.path()
        {
            let selected_path = path.to_string_lossy().into_owned();
            *value.borrow_mut() = selected_path.clone();
            update_file_path_display(&display, &selected_path);
            update_metadata_label(&metadata, &selected_path);
            if let Some(on_changed) = on_changed.as_ref() {
                on_changed();
            }
        }
        dialog.close();
    });

    dialog.present();
}

/// Opens a SQLite database read-only and samples lightweight metadata for the UI.
pub(crate) fn inspect_database(database_path: &str) -> Result<SqliteDatabaseSummary, String> {
    let path = Path::new(database_path);
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Unable to access {}: {error}", path.display()))?;
    if !metadata.is_file() {
        return Err(format!("{} is not a file.", path.display()));
    }

    /*
     * Read-only mode lets the app verify arbitrary database files without
     * mutating them or taking unnecessary write locks.
     */
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| format!("Unable to open as a SQLite database: {error}"))?;

    let mut statement = connection
        .prepare(
            "SELECT name
             FROM sqlite_master
             WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
        )
        .map_err(|error| format!("Unable to read the SQLite schema: {error}"))?;
    let table_names = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| format!("Unable to enumerate SQLite tables: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Unable to decode a SQLite table name: {error}"))?;

    let mut sorted_table_names = table_names;
    sorted_table_names.sort_by(|left, right| alphanumeric_compare(left, right));

    let sampled_tables = sorted_table_names
        .iter()
        .take(SQLITE_TABLE_SAMPLE_LIMIT)
        .map(|table_name| {
            Ok(SqliteTableSummary {
                name: table_name.clone(),
                row_count: count_table_rows(&connection, table_name)?,
                table_size_bytes: table_physical_size_bytes(&connection, table_name),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    Ok(SqliteDatabaseSummary {
        file_size_bytes: metadata.len(),
        sampled_tables,
        total_table_count: sorted_table_names.len(),
    })
}

/// Counts rows in one SQLite table after escaping its identifier safely.
fn count_table_rows(connection: &Connection, table_name: &str) -> Result<i64, String> {
    let escaped_table_name = table_name.replace('"', "\"\"");
    let sql = format!("SELECT COUNT(*) FROM \"{escaped_table_name}\"");
    connection
        .query_row(&sql, [], |row| row.get::<_, i64>(0))
        .map_err(|error| format!("Unable to count rows for table {table_name}: {error}"))
}

/// Returns the physical SQLite page size used by one table, if `dbstat` is available.
fn table_physical_size_bytes(connection: &Connection, table_name: &str) -> Option<u64> {
    let mut statement = connection
        .prepare("SELECT SUM(pgsize) FROM dbstat WHERE name = ?1")
        .ok()?;

    statement
        .query_row([table_name], |row| row.get::<_, Option<i64>>(0))
        .ok()
        .flatten()
        .map(|size| size.max(0) as u64)
}

/// Formats one SQLite summary into the multi-line text block shown in the UI.
fn format_summary(summary: &SqliteDatabaseSummary) -> String {
    let mut lines = vec![format!(
        "File size: {}",
        human_readable_file_size(summary.file_size_bytes)
    )];

    if summary.total_table_count == 0 {
        lines.push(String::from("Tables:"));
        lines.push(String::from("No user tables."));
        return lines.join("\n");
    }

    lines.push(String::from("Tables:"));
    for table in &summary.sampled_tables {
        lines.push(format!(
            "{} ({} rows)",
            table.name,
            human_readable_row_count(table.row_count)
        ));
    }

    if summary.total_table_count > summary.sampled_tables.len() {
        lines.push(format!(
            "+ {} more.",
            summary.total_table_count - summary.sampled_tables.len()
        ));
    }

    lines.join("\n")
}

/// Formats byte counts into short human-readable file sizes for the UI.
pub(crate) fn human_readable_file_size(size_in_bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = size_in_bytes as f64;
    let mut unit_index = 0;

    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }

    if unit_index == 0 || size >= 10.0 {
        format!("{size:.0} {}", UNITS[unit_index])
    } else {
        format!("{size:.1} {}", UNITS[unit_index])
    }
}

/// Formats row counts compactly so large table samples remain easy to scan.
pub(crate) fn human_readable_row_count(row_count: i64) -> String {
    let row_count = row_count.max(0) as f64;
    if row_count >= 1_000_000_000.0 {
        format!("{:.1}B", row_count / 1_000_000_000.0)
    } else if row_count >= 1_000_000.0 {
        format!("{:.1}M", row_count / 1_000_000.0)
    } else if row_count >= 1_000.0 {
        format!("{:.1}k", row_count / 1_000.0)
    } else {
        format!("{row_count:.0}")
    }
}

/// Compares strings using a simple alpha-numeric ordering for table names.
fn alphanumeric_compare(left: &str, right: &str) -> Ordering {
    let left_chunks = split_alphanumeric_chunks(left);
    let right_chunks = split_alphanumeric_chunks(right);

    for (left_chunk, right_chunk) in left_chunks.iter().zip(right_chunks.iter()) {
        let ordering = match (left_chunk.parse::<u64>(), right_chunk.parse::<u64>()) {
            (Ok(left_number), Ok(right_number)) => left_number.cmp(&right_number),
            _ => left_chunk
                .to_ascii_lowercase()
                .cmp(&right_chunk.to_ascii_lowercase()),
        };

        if ordering != Ordering::Equal {
            return ordering;
        }
    }

    left_chunks.len().cmp(&right_chunks.len())
}

/// Splits text into alternating numeric and non-numeric chunks for natural sorting.
fn split_alphanumeric_chunks(value: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut current_is_digit = None;

    for character in value.chars() {
        let is_digit = character.is_ascii_digit();
        if current_is_digit == Some(is_digit) || current.is_empty() {
            current.push(character);
            current_is_digit = Some(is_digit);
            continue;
        }

        chunks.push(current);
        current = String::from(character);
        current_is_digit = Some(is_digit);
    }

    if !current.is_empty() {
        chunks.push(current);
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Builds a unique test database path under the process temp directory.
    fn unique_test_database_path(test_name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("System clock should be later than the unix epoch for tests.")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "akhsia-{test_name}-{}-{nanos}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn alphanumeric_compare_sorts_numeric_suffixes_naturally() {
        /*
         * Table names commonly end in numeric suffixes. This test makes sure
         * the sorting logic keeps table2 ahead of table10 instead of using a
         * plain lexical ordering that would surprise users.
         */
        let mut table_names = vec![
            String::from("table10"),
            String::from("table2"),
            String::from("table1"),
        ];
        table_names.sort_by(|left, right| alphanumeric_compare(left, right));

        assert_eq!(
            table_names,
            vec![
                String::from("table1"),
                String::from("table2"),
                String::from("table10")
            ],
            "SQLite table names should use a natural sort order in the UI sample."
        );
    }

    #[test]
    fn format_summary_includes_file_size_tables_and_more_marker() {
        /*
         * The metadata block is meant to be pasted directly into the dialog,
         * so this test locks down the multi-line structure and the compact row
         * count formatting users will rely on when scanning large databases.
         */
        let summary = SqliteDatabaseSummary {
            file_size_bytes: 15 * 1024 * 1024,
            sampled_tables: vec![
                SqliteTableSummary {
                    name: String::from("table_name_1"),
                    row_count: 1_000,
                    table_size_bytes: None,
                },
                SqliteTableSummary {
                    name: String::from("table_name_2"),
                    row_count: 450,
                    table_size_bytes: None,
                },
                SqliteTableSummary {
                    name: String::from("table_name_3"),
                    row_count: 1_200_000,
                    table_size_bytes: None,
                },
            ],
            total_table_count: 10,
        };

        assert_eq!(
            format_summary(&summary),
            "File size: 15 MB\nTables:\ntable_name_1 (1.0k rows)\ntable_name_2 (450 rows)\ntable_name_3 (1.2M rows)\n+ 7 more.",
            "SQLite summaries should show the sampled tables in a stable multi-line layout."
        );
    }

    #[test]
    fn inspect_database_reads_sorted_table_sample_and_counts() {
        /*
         * This test exercises the real SQLite inspection path so regressions
         * in schema enumeration or row counting fail before they reach the GTK
         * UI layer.
         */
        let database_path = unique_test_database_path("inspect");
        let connection = Connection::open(&database_path)
            .expect("Test should be able to create a temporary SQLite database.");
        connection
            .execute_batch(
                "CREATE TABLE table10 (id INTEGER);
                 CREATE TABLE table2 (id INTEGER);
                 CREATE TABLE table1 (id INTEGER);
                 INSERT INTO table10 (id) VALUES (1), (2);
                 INSERT INTO table2 (id) VALUES (1);
                 INSERT INTO table1 (id) VALUES (1), (2), (3);",
            )
            .expect("Test SQLite database schema should be created successfully.");
        drop(connection);

        let summary = inspect_database(
            database_path
                .to_str()
                .expect("Temporary test database path should be valid UTF-8."),
        )
        .expect("SQLite inspection should succeed for a valid temporary database.");

        assert_eq!(
            summary
                .sampled_tables
                .iter()
                .map(|table| table.name.as_str())
                .collect::<Vec<_>>(),
            vec!["table1", "table2", "table10"],
            "SQLite inspection should return tables in alpha-numeric order."
        );
        assert_eq!(
            summary
                .sampled_tables
                .iter()
                .map(|table| table.row_count)
                .collect::<Vec<_>>(),
            vec![3, 1, 2],
            "SQLite inspection should preserve exact row counts for the sampled tables."
        );
        assert_eq!(
            summary.total_table_count, 3,
            "SQLite inspection should report the total number of user tables."
        );

        fs::remove_file(&database_path)
            .expect("Temporary SQLite database should be removable after inspection.");
    }
}
