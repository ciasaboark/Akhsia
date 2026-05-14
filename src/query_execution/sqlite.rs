use std::sync::mpsc;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};

use super::ReportExecutionEvent;
use super::ReportExecutionUpdate;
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
    use super::sqlite_value_to_string;
    use rusqlite::types::ValueRef;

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
}
