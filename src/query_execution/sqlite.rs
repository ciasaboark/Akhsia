use std::sync::mpsc;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};

use super::ReportExecutionEvent;
use super::ReportExecutionUpdate;
use crate::sql_completion::{SqlMetadata, SqlSchemaMetadata, SqlTableMetadata};
use crate::state::{ConnectionProfile, ResultColumn, ResultRow};

const SQLITE_ROW_CHUNK_SIZE: usize = 100;

/// Executes the query and materializes the returned result set into memory through rusqlite.
pub(crate) fn execute_query(
    connection_profile: &ConnectionProfile,
    query_text: &str,
    sender: &mpsc::Sender<ReportExecutionEvent>,
    report_id: u64,
    execution_token: u64,
) -> Result<usize, String> {
    let database_path = field_value(connection_profile, "database_file").ok_or_else(|| {
        String::from("The selected SQLite connection is missing its database file path.")
    })?;
    let connection = Connection::open_with_flags(
        &database_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| format!("Unable to connect: {error}"))?;
    let mut statement = connection
        .prepare(query_text)
        .map_err(|error| format!("Unable to execute query: {error}"))?;

    let columns = statement
        .column_names()
        .iter()
        .map(|name| ResultColumn {
            name: (*name).to_string(),
        })
        .collect::<Vec<_>>();

    let _ = sender.send(ReportExecutionEvent {
        report_id,
        execution_token,
        update: ReportExecutionUpdate::Started {
            columns: columns.clone(),
        },
    });

    if columns.is_empty() {
        statement
            .execute([])
            .map_err(|error| format!("Unable to execute query: {error}"))?;
        return Ok(0);
    }

    let mut rows_read = 0usize;
    let mut pending_rows = Vec::with_capacity(SQLITE_ROW_CHUNK_SIZE);
    let mut query_rows = statement
        .query([])
        .map_err(|error| format!("Unable to execute query: {error}"))?;

    while let Some(row) = query_rows
        .next()
        .map_err(|error| format!("Unable to fetch query rows: {error}"))?
    {
        let mut values = Vec::with_capacity(columns.len());
        for column_index in 0..columns.len() {
            values.push(sqlite_value_to_string(row.get_ref(column_index).map_err(
                |error| format!("Unable to read a SQLite cell value: {error}"),
            )?));
        }

        pending_rows.push(ResultRow { values });
        rows_read += 1;

        if pending_rows.len() >= SQLITE_ROW_CHUNK_SIZE {
            let _ = sender.send(ReportExecutionEvent {
                report_id,
                execution_token,
                update: ReportExecutionUpdate::RowsChunk {
                    rows: std::mem::take(&mut pending_rows),
                    rows_read,
                },
            });
        }
    }

    if !pending_rows.is_empty() {
        let _ = sender.send(ReportExecutionEvent {
            report_id,
            execution_token,
            update: ReportExecutionUpdate::RowsChunk {
                rows: pending_rows,
                rows_read,
            },
        });
    }

    Ok(rows_read)
}

/// Reads SQLite schema/table/column metadata for SQL editor completion.
pub(crate) fn inspect_metadata(
    connection_profile: &ConnectionProfile,
) -> Result<SqlMetadata, String> {
    let database_path = field_value(connection_profile, "database_file").ok_or_else(|| {
        String::from("The selected SQLite connection is missing its database file path.")
    })?;
    let connection = Connection::open_with_flags(
        &database_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| format!("Unable to inspect SQLite metadata: {error}"))?;
    let mut table_statement = connection
        .prepare(
            "select name
             from sqlite_schema
             where type in ('table', 'view')
               and name not like 'sqlite_%'
             order by name collate nocase",
        )
        .map_err(|error| format!("Unable to inspect SQLite tables: {error}"))?;
    let table_names = table_statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| format!("Unable to read SQLite tables: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Unable to read SQLite table metadata: {error}"))?;

    let mut tables = Vec::with_capacity(table_names.len());
    for table_name in table_names {
        let mut column_statement = connection
            .prepare("select name from pragma_table_info(?1) order by cid")
            .map_err(|error| {
                format!("Unable to inspect SQLite columns for {table_name}: {error}")
            })?;
        let columns = column_statement
            .query_map([table_name.as_str()], |row| row.get::<_, String>(0))
            .map_err(|error| format!("Unable to read SQLite columns for {table_name}: {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| {
                format!("Unable to read SQLite column metadata for {table_name}: {error}")
            })?;

        tables.push(SqlTableMetadata {
            name: table_name,
            columns,
        });
    }

    Ok(SqlMetadata {
        schemas: vec![SqlSchemaMetadata {
            name: String::from("main"),
            tables,
        }],
    })
}

/// Returns the first saved field value matching the supplied key.
fn field_value(connection_profile: &ConnectionProfile, key: &str) -> Option<String> {
    connection_profile
        .fields
        .iter()
        .find(|field| field.key == key)
        .map(|field| field.value.clone())
        .filter(|value| !value.trim().is_empty())
}

/// Converts one rusqlite value reference into the string-oriented report result model.
fn sqlite_value_to_string(value: ValueRef<'_>) -> String {
    match value {
        ValueRef::Null => String::from("NULL"),
        ValueRef::Integer(value) => value.to_string(),
        ValueRef::Real(value) => value.to_string(),
        ValueRef::Text(value) => String::from_utf8_lossy(value).into_owned(),
        ValueRef::Blob(value) => format!("<{} bytes>", value.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::{inspect_metadata, sqlite_value_to_string};
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};
    use rusqlite::Connection;
    use rusqlite::types::ValueRef;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn sqlite_values_are_rendered_into_user_visible_strings() {
        assert_eq!(sqlite_value_to_string(ValueRef::Null), "NULL");
        assert_eq!(sqlite_value_to_string(ValueRef::Integer(42)), "42");
        assert_eq!(sqlite_value_to_string(ValueRef::Real(3.5)), "3.5");
        assert_eq!(sqlite_value_to_string(ValueRef::Text(b"hello")), "hello");
        assert_eq!(
            sqlite_value_to_string(ValueRef::Blob(&[1, 2, 3])),
            "<3 bytes>"
        );
    }

    /// Creates a temporary SQLite database path for metadata inspection tests.
    fn temp_database_path() -> PathBuf {
        let unique_suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("System clock should be after the Unix epoch for test paths.")
            .as_nanos();
        std::env::temp_dir().join(format!("akhsia-sqlite-metadata-{unique_suffix}.sqlite"))
    }

    /// Builds a SQLite profile pointing at one database path.
    fn sqlite_profile(database_path: &str) -> ConnectionProfile {
        ConnectionProfile {
            id: 1,
            name: String::from("SQLite Test"),
            description: None,
            connection_type: ConnectionType::Sqlite,
            driver_name: String::from("SQLite"),
            fields: vec![ConnectionFieldValue {
                key: String::from("database_file"),
                label: String::from("Database File"),
                value: database_path.to_string(),
                required: true,
                mask_in_ui: false,
                exclude_from_export: false,
            }],
        }
    }

    #[test]
    fn sqlite_metadata_inspection_reads_tables_views_and_columns() {
        /*
         * SQL completion needs metadata without executing the report query. Use
         * a real temporary SQLite file so this test covers the PRAGMA path used
         * by the application.
         */
        let database_path = temp_database_path();
        let connection = Connection::open(&database_path)
            .expect("Test should be able to create a temporary SQLite database.");
        connection
            .execute_batch(
                "
                create table device_log (
                    id integer primary key,
                    device_id text not null,
                    created_at text
                );
                create view active_devices as
                    select id, device_id from device_log;
                ",
            )
            .expect("Test should be able to create SQLite metadata fixtures.");
        drop(connection);

        let profile = sqlite_profile(
            database_path
                .to_str()
                .expect("Temporary database path should be valid UTF-8 for the profile."),
        );
        let metadata =
            inspect_metadata(&profile).expect("SQLite metadata inspection should succeed.");
        let schema = metadata
            .schemas
            .first()
            .expect("SQLite metadata should expose the main schema.");

        assert_eq!(
            schema.name, "main",
            "SQLite metadata should use the default main schema name."
        );
        assert!(
            schema.tables.iter().any(|table| table.name == "device_log"
                && table.columns == ["id", "device_id", "created_at"]),
            "SQLite metadata should include table columns in database order."
        );
        assert!(
            schema
                .tables
                .iter()
                .any(|table| table.name == "active_devices"
                    && table.columns == ["id", "device_id"]),
            "SQLite metadata should include view columns."
        );

        fs::remove_file(database_path).expect("Test should clean up temporary SQLite database.");
    }
}
