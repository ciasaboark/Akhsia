use std::sync::mpsc;

use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, InterruptHandle, OpenFlags, Statement, params_from_iter};

use super::ReportExecutionEvent;
use super::ReportExecutionUpdate;
use super::{QueryExecutionFailurePolicyV1, QueryParameter};
use crate::sql_completion::{SqlMetadata, SqlSchemaMetadata, SqlTableMetadata};
use crate::formatting::DataKind;
use crate::state::{ConnectionProfile, ResultCell, ResultColumn, ResultRow};

const SQLITE_ROW_CHUNK_SIZE: usize = 100;

/// Executes the query and materializes the returned result set into memory through rusqlite.
#[cfg(test)]
fn execute_query(
    connection_profile: &ConnectionProfile,
    query: &super::ApprovedQuery,
    sender: &mpsc::Sender<ReportExecutionEvent>,
    report_id: u64,
    execution_token: u64,
    connection_name: &str,
    query_index: usize,
) -> Result<usize, String> {
    let connection = connect(connection_profile)?;
    execute_query_on_connection(
        &connection,
        query,
        sender,
        report_id,
        execution_token,
        connection_name,
        query_index,
    )
}

/// Opens a SQLite connection with the access mode selected in its saved profile.
#[cfg(test)]
fn connect(connection_profile: &ConnectionProfile) -> Result<Connection, String> {
    connect_classified(connection_profile).map_err(|failure| failure.message)
}

/// Like `connect`, but a failure says when the database file does not exist.
///
/// That is read from the file system, not from the error text.
pub(super) fn connect_classified(
    connection_profile: &ConnectionProfile,
) -> Result<Connection, super::ConnectFailure> {
    let database_path = field_value(connection_profile, "database_file").ok_or_else(|| {
        String::from("The selected SQLite connection is missing its database file path.")
    })?;
    // Opening a saved connection must not create a new file if its database has disappeared.
    let access = if connection_profile.allow_writes {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    Connection::open_with_flags(
        &database_path,
        access | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| super::ConnectFailure {
        message: format!("Unable to connect: {error}"),
        kind: (!std::path::Path::new(&database_path).exists())
            .then_some(crate::state::FailureKind::DatabaseFileMissing),
    })
}

/// Executes a query against an existing SQLite connection.
pub(super) fn execute_query_on_connection(
    connection: &Connection,
    query: &super::ApprovedQuery,
    sender: &mpsc::Sender<ReportExecutionEvent>,
    report_id: u64,
    execution_token: u64,
    connection_name: &str,
    query_index: usize,
) -> Result<usize, String> {
    let approval = query;
    if approval.is_cancelled() { return Ok(0); }
    let query = approval.query();
    let mut statement = connection
        .prepare(&query.sql)
        .map_err(|error| format!("Unable to execute query: {error}"))?;
    let sqlite_params = sqlite_parameter_values(&query.params)?;

    let columns = statement
        .column_names()
        .iter()
        .map(|name| ResultColumn::new((*name).to_string(), None))
        .collect::<Vec<_>>();
    let mut columns = columns;
    super::select_sources::annotate_result_columns(&mut columns, &query.sql);
    // The database's own origin (table and column) beats anything parsed from the SQL text.
    let origins: Vec<Option<(String, String)>> = statement
        .columns_with_metadata()
        .iter()
        .map(|column| match (column.table_name(), column.origin_name()) {
            (Some(table), Some(origin)) => Some((table.to_string(), origin.to_string())),
            _ => None,
        })
        .collect();
    super::select_sources::apply_origins(&mut columns, &origins);
    for (column, declared) in columns.iter_mut().zip(statement.columns()) {
        column.kind = data_kind_from_declared_type(declared.decl_type());
    }

    let _ = sender.send(ReportExecutionEvent {
        report_id,
        execution_token,
        connection_name: connection_name.to_string(),
        query_index,
        update: ReportExecutionUpdate::Started {
            columns: columns.clone(),
        },
    });

    // Preparation/metadata work may have outlived a cancellation. Recheck at
    // the SQLite step boundary, especially before an approved write executes.
    if approval.is_cancelled() { return Ok(0); }
    if columns.is_empty() {
        statement
            .execute(params_from_iter(sqlite_params.iter()))
            .map_err(|error| format!("Unable to execute query: {error}"))?;
        return Ok(0);
    }

    // Only a query that changes nothing is stopped part way. A write that has started is left to finish.
    let interrupt = statement.readonly().then(|| connection.get_interrupt_handle());
    let result = interrupting_when_cancelled(interrupt, approval, || {
        send_rows(&mut statement, &sqlite_params, columns.len(), sender, report_id, execution_token, connection_name, query_index)
    });
    // The error that an interrupted query ends with is the cancellation, not a failure of the query.
    if approval.is_cancelled() { return Ok(0); }
    result
}

/// How often a running query looks for its cancellation.
const SQLITE_CANCEL_POLL: std::time::Duration = std::time::Duration::from_millis(50);

/// Runs `work`, interrupting the connection for as long as the query is cancelled and `work` has not returned.
///
/// SQLite forgets an interrupt that arrives before the statement takes its first step, so it is repeated.
fn interrupting_when_cancelled<T>(
    interrupt: Option<InterruptHandle>,
    approval: &super::ApprovedQuery,
    work: impl FnOnce() -> T,
) -> T {
    let Some(interrupt) = interrupt else { return work() };
    let cancellation = approval.cancellation_handle();
    std::thread::scope(|scope| {
        let (finished, running) = mpsc::channel::<()>();
        scope.spawn(move || {
            // The sender is dropped, and the wait ends at once, when the work is done.
            while running.recv_timeout(SQLITE_CANCEL_POLL) == Err(mpsc::RecvTimeoutError::Timeout) {
                if cancellation.is_cancelled() {
                    interrupt.interrupt();
                }
            }
        });
        let result = work();
        drop(finished);
        result
    })
}

/// Steps through the statement's rows and sends them on in chunks.
#[allow(clippy::too_many_arguments)]
fn send_rows(
    statement: &mut Statement<'_>,
    sqlite_params: &[Value],
    column_count: usize,
    sender: &mpsc::Sender<ReportExecutionEvent>,
    report_id: u64,
    execution_token: u64,
    connection_name: &str,
    query_index: usize,
) -> Result<usize, String> {
    let mut rows_read = 0usize;
    let mut pending_rows = Vec::with_capacity(SQLITE_ROW_CHUNK_SIZE);
    let mut query_rows = statement
        .query(params_from_iter(sqlite_params.iter()))
        .map_err(|error| format!("Unable to execute query: {error}"))?;

    while let Some(row) = query_rows
        .next()
        .map_err(|error| format!("Unable to fetch query rows: {error}"))?
    {
        let mut values = Vec::with_capacity(column_count);
        for column_index in 0..column_count {
            values.push(sqlite_value_to_cell(row.get_ref(column_index).map_err(
                |error| format!("Unable to read a SQLite cell value: {error}"),
            )?));
        }

        pending_rows.push(ResultRow { values });
        rows_read += 1;

        if pending_rows.len() >= SQLITE_ROW_CHUNK_SIZE {
            let _ = sender.send(ReportExecutionEvent {
                report_id,
                execution_token,
                connection_name: connection_name.to_string(),
                query_index,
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
            connection_name: connection_name.to_string(),
            query_index,
            update: ReportExecutionUpdate::RowsChunk {
                rows: pending_rows,
                rows_read,
            },
        });
    }

    Ok(rows_read)
}

/// Returns the fallback policy used for SQLite query failures.
pub(crate) fn sqlite_failure_policy() -> QueryExecutionFailurePolicyV1 {
    QueryExecutionFailurePolicyV1::FailBatch
}

/// Converts generic prompt parameters into rusqlite values for positional binding.
fn sqlite_parameter_values(params: &[QueryParameter]) -> Result<Vec<Value>, String> {
    params
        .iter()
        .map(|param| match param {
            QueryParameter::Text(value) => Ok(Value::Text(value.clone())),
            QueryParameter::Number(value) => sqlite_number_parameter_value(value),
        })
        .collect()
}

/// Parses one number prompt into the most specific SQLite numeric value available.
fn sqlite_number_parameter_value(value: &str) -> Result<Value, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(String::from(
            "Unable to bind an empty value for a numeric prompt.",
        ));
    }

    /*
     * Preserve integer values as integers so equality checks against integer
     * columns do not depend on floating-point representation. Fall back to REAL
     * for decimal and scientific notation values.
     */
    if !trimmed.contains(['.', 'e', 'E'])
        && let Ok(value) = trimmed.parse::<i64>()
    {
        return Ok(Value::Integer(value));
    }

    trimmed
        .parse::<f64>()
        .map(Value::Real)
        .map_err(|_| format!("Unable to bind numeric prompt value '{trimmed}' as a number."))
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

/// A table or view of a database, with its columns when those were asked for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TableStructure {
    pub(crate) name: String,
    /// `table` or `view`.
    pub(crate) kind: String,
    /// Each column's name and the type it was declared with, which is empty when it has none.
    pub(crate) columns: Vec<(String, String)>,
}

/// Reads which tables and views there are, and the columns of those that `with_columns` picks. The database is opened
/// for reading only, whatever the connection allows.
pub(crate) fn read_structure(profile: &ConnectionProfile, with_columns: impl Fn(&str) -> bool) -> Result<Vec<TableStructure>, String> {
    let path = field_value(profile, "database_file").ok_or("The SQLite connection is missing its database file path.")?;
    let failed = |error: rusqlite::Error| format!("The database's structure could not be read: {error}");
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(failed)?;
    let pairs = |sql: &str, parameters: &[&str]| -> Result<Vec<(String, String)>, rusqlite::Error> {
        let mut statement = connection.prepare(sql)?;
        let rows = statement.query_map(rusqlite::params_from_iter(parameters), |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect()
    };
    let listed = "select name, type from sqlite_schema where type in ('table', 'view') and name not like 'sqlite_%' order by name collate nocase";
    let columns = "select name, coalesce(type, '') from pragma_table_info(?1) order by cid";
    let tables = pairs(listed, &[]).map_err(failed)?;
    tables
        .into_iter()
        .map(|(name, kind)| {
            let columns = if with_columns(&name) { pairs(columns, &[&name]).map_err(failed)? } else { Vec::new() };
            Ok(TableStructure { name, kind, columns })
        })
        .collect()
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
fn sqlite_value_to_cell(value: ValueRef<'_>) -> ResultCell {
    match value {
        ValueRef::Null => ResultCell::null(),
        ValueRef::Integer(value) => ResultCell::value(value.to_string()),
        ValueRef::Real(value) => ResultCell::value(value.to_string()),
        ValueRef::Text(value) => ResultCell::value(String::from_utf8_lossy(value).into_owned()),
        ValueRef::Blob(value) => ResultCell::value(format!("<{} bytes>", value.len())),
    }
}

/// Maps a declared column type to a value kind.
///
/// Declared types are free text, so only clear numeric, boolean and date/time names are
/// trusted. Everything else stays unknown and the values decide.
fn data_kind_from_declared_type(declared: Option<&str>) -> DataKind {
    let Some(declared) = declared else { return DataKind::Unknown };
    let declared = declared.to_ascii_uppercase();
    let has = |word: &str| declared.contains(word);
    if has("DATETIME") || has("TIMESTAMP") {
        DataKind::DateTime
    } else if has("DATE") {
        DataKind::Date
    } else if has("TIME") {
        DataKind::Time
    } else if has("BOOL") {
        DataKind::Boolean
    } else if has("INT") || has("REAL") || has("FLOA") || has("DOUB") || has("DECIMAL") || has("NUMERIC") {
        DataKind::Number
    } else {
        DataKind::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::data_kind_from_declared_type;
    use crate::formatting::DataKind;

    #[test]
    fn declared_types_are_trusted_only_when_they_clearly_name_a_kind() {
        let kind = |declared| data_kind_from_declared_type(Some(declared));
        assert_eq!(kind("INTEGER"), DataKind::Number);
        assert_eq!(kind("bigint"), DataKind::Number);
        assert_eq!(kind("DECIMAL(10,2)"), DataKind::Number);
        assert_eq!(kind("DOUBLE PRECISION"), DataKind::Number);
        assert_eq!(kind("BOOLEAN"), DataKind::Boolean);
        assert_eq!(kind("DATE"), DataKind::Date);
        assert_eq!(kind("TIME"), DataKind::Time);
        assert_eq!(kind("DATETIME"), DataKind::DateTime);
        assert_eq!(kind("TIMESTAMP"), DataKind::DateTime);
        assert_eq!(kind("TEXT"), DataKind::Unknown);
        assert_eq!(kind("VARCHAR(20)"), DataKind::Unknown);
        assert_eq!(kind(""), DataKind::Unknown);
        assert_eq!(data_kind_from_declared_type(None), DataKind::Unknown);
    }

    /// Verify the database itself enforces the mode, independently of the SQL editor's safety
    /// checks. Enabling writes must permit DML but must not silently create a missing database.
    #[test]
    fn access_mode_controls_sqlite_writes_without_creating_missing_files() {
        let path = std::env::temp_dir().join(format!("akhsia-access-{}.sqlite", uuid::Uuid::new_v4()));
        let setup = rusqlite::Connection::open(&path).unwrap();
        setup.execute_batch("CREATE TABLE entries(value INTEGER); INSERT INTO entries VALUES(1)").unwrap();
        drop(setup);
        let mut profile = sqlite_profile(path.to_str().unwrap());
        let read_only = super::connect(&profile).unwrap();
        assert_eq!(read_only.query_row("SELECT value FROM entries", [], |row| row.get::<_, i64>(0)).unwrap(), 1);
        assert!(read_only.execute("INSERT INTO entries VALUES(2)", []).is_err());
        drop(read_only);

        // An explicit opt-in opens the same file read/write instead of bypassing SQL checks.
        profile.allow_writes = true;
        let writable = super::connect(&profile).unwrap();
        writable.execute("INSERT INTO entries VALUES(2)", []).unwrap();
        assert_eq!(writable.query_row("SELECT COUNT(*) FROM entries", [], |row| row.get::<_, i64>(0)).unwrap(), 2);
        drop(writable);
        std::fs::remove_file(&path).unwrap();
        assert!(super::connect(&profile).is_err());
        assert!(!path.exists(), "Read/write mode must not create missing connection files.");
    }

    use super::{
        execute_query, inspect_metadata, sqlite_failure_policy, sqlite_number_parameter_value,
        sqlite_value_to_cell,
    };
    use crate::query_execution::{
        ExecutableQuery, QueryExecutionFailurePolicyV1, QueryParameter, ReportExecutionUpdate,
    };
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType, ResultCell};
    use rusqlite::Connection;
    use rusqlite::types::{Value, ValueRef};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn sqlite_values_are_rendered_into_user_visible_strings() {
        assert_eq!(sqlite_value_to_cell(ValueRef::Null).text, None);
        assert_eq!(
            sqlite_value_to_cell(ValueRef::Integer(42)).text_or_null(),
            "42"
        );
        assert_eq!(
            sqlite_value_to_cell(ValueRef::Real(3.5)).text_or_null(),
            "3.5"
        );
        assert_eq!(
            sqlite_value_to_cell(ValueRef::Text(b"hello")).text_or_null(),
            "hello"
        );
        assert_eq!(
            sqlite_value_to_cell(ValueRef::Blob(&[1, 2, 3])).text_or_null(),
            "<3 bytes>"
        );
    }

    #[test]
    fn sqlite_number_parameters_preserve_integer_and_real_values() {
        /*
         * Prompt values arrive as strings from the UI, but SQLite should still
         * receive numeric prompts as numeric bind values. This protects common
         * integer equality filters while still allowing decimal input.
         */
        assert_eq!(
            sqlite_number_parameter_value("42"),
            Ok(Value::Integer(42)),
            "Whole-number prompt values should bind as SQLite integers."
        );
        assert_eq!(
            sqlite_number_parameter_value("3.25"),
            Ok(Value::Real(3.25)),
            "Decimal prompt values should bind as SQLite real numbers."
        );
        assert!(
            sqlite_number_parameter_value("not a number").is_err(),
            "Invalid numeric prompt values should fail before rusqlite executes the statement."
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
            allow_writes: false,
            supports_schemas: false,
            schemas: Vec::new(),
            schemas_fetched: false,
        }
    }

    #[test]
    fn a_missing_database_file_is_reported_as_such_without_reading_the_error_text() {
        use crate::state::FailureKind;
        let mut missing = temp_database_path();
        missing.set_extension("gone");
        let failure = super::connect_classified(&sqlite_profile(missing.to_str().unwrap()))
            .expect_err("A database file that does not exist cannot be opened read-only.");
        assert_eq!(failure.kind, Some(FailureKind::DatabaseFileMissing));

        // A file that exists but cannot be used is not "missing".
        let existing = temp_database_path();
        std::fs::write(&existing, b"not a database").unwrap();
        let profile = sqlite_profile(existing.to_str().unwrap());
        if let Err(failure) = super::connect_classified(&profile).and_then(|connection| {
            connection
                .execute_batch("select * from sqlite_master")
                .map_err(|error| super::super::ConnectFailure::from(error.to_string()))
        }) {
            assert_ne!(failure.kind, Some(FailureKind::DatabaseFileMissing));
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

    #[test]
    fn sqlite_execution_binds_prompt_parameters() {
        /*
         * This test exercises the same SQLite execution function used by the
         * app. A name containing a quote proves the value is not being pasted
         * into the SQL string as a literal.
         */
        let database_path = temp_database_path();
        let connection = Connection::open(&database_path)
            .expect("Test should be able to create a temporary SQLite database.");
        connection
            .execute_batch(
                "
                create table people (
                    id integer primary key,
                    name text not null
                );
                insert into people (id, name) values (1, 'O''Brien');
                insert into people (id, name) values (2, 'Smith');
                ",
            )
            .expect("Test should be able to create SQLite rows for parameter binding.");
        drop(connection);

        let profile = sqlite_profile(
            database_path
                .to_str()
                .expect("Temporary database path should be valid UTF-8 for the profile."),
        );
        let query = ExecutableQuery {
            sql: String::from("select name from people where id = ? and name = ?"),
            params: vec![
                QueryParameter::Number(String::from("1")),
                QueryParameter::Text(String::from("O'Brien")),
            ],
        };
        let (sender, receiver) = mpsc::channel();

        let query = super::super::ApprovedQuery::for_test(query);
        let row_count = execute_query(&profile, &query, &sender, 7, 11, "SQLite Test", 0)
            .expect("SQLite execution should bind prompt parameters and fetch the matching row.");

        assert_eq!(
            row_count, 1,
            "The parameterized SQLite query should return exactly the quoted-name row."
        );
        let rows = receiver
            .try_iter()
            .filter_map(|event| match event.update {
                ReportExecutionUpdate::RowsChunk { rows, .. } => Some(rows),
                _ => None,
            })
            .flatten()
            .collect::<Vec<_>>();
        assert_eq!(
            rows[0].values,
            vec![ResultCell::value(String::from("O'Brien"))],
            "Fetched row values should come from the bound parameter query result."
        );

        fs::remove_file(database_path).expect("Test should clean up temporary SQLite database.");
    }

    /// Cancelling must stop a query that SQLite is already working on, not only one that has yet to start.
    #[test]
    fn cancelling_a_running_query_stops_it() {
        // Counting this far takes tens of seconds, so a prompt return means the query was interrupted.
        let query = super::super::ApprovedQuery::for_test(ExecutableQuery {
            sql: String::from("WITH RECURSIVE numbers(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM numbers WHERE n < 100000000) SELECT SUM(n) FROM numbers"),
            params: Vec::new(),
        });
        let cancellation = query.cancellation_handle();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            cancellation.cancel();
        });
        let connection = Connection::open_in_memory().expect("an in-memory database");
        let (sender, _receiver) = mpsc::channel();
        let started = std::time::Instant::now();
        let result = super::execute_query_on_connection(&connection, &query, &sender, 1, 1, "test", 0);
        canceller.join().unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "the query ran on for {:?}", started.elapsed());
        assert_eq!(result, Ok(0), "a cancelled query is not a failure");
        // The connection is reused for later queries, which the cancellation must not affect.
        assert_eq!(connection.query_row("SELECT 1", [], |row| row.get::<_, i64>(0)).unwrap(), 1);
    }

    #[test]
    fn sqlite_failure_policy_is_batch_fatal() {
        assert_eq!(
            sqlite_failure_policy(),
            QueryExecutionFailurePolicyV1::FailBatch,
            "SQLite failures should default to the batch-fatal policy so later queued queries in the same batch stop."
        );
    }
    /// Runs a query on an in-memory database and assembles its result the way the app does.
    fn run_and_assemble(sql: &str, setup: &str) -> (crate::state::QueryResult, usize, Vec<DataKind>) {
        use crate::query_execution::{ApprovedQuery, ExecutableQuery, ReportExecutionUpdate};
        let connection = rusqlite::Connection::open_in_memory().expect("an in-memory database");
        connection.execute_batch(setup).expect("the table is filled");
        let (sender, receiver) = std::sync::mpsc::channel();
        let query = ApprovedQuery::read_only(ExecutableQuery { sql: sql.to_string(), params: Vec::new() }, "Generic SQL")
            .expect("a read-only query");
        super::execute_query_on_connection(&connection, &query, &sender, 1, 1, "test", 0).expect("the query runs");

        let mut result = None;
        let mut chunks = 0;
        let mut kinds_at_start = Vec::new();
        for event in receiver.try_iter() {
            match event.update {
                ReportExecutionUpdate::Started { columns } => {
                    kinds_at_start = columns.iter().map(|column| column.kind).collect();
                    result = Some(crate::state::QueryResult::started(columns));
                }
                ReportExecutionUpdate::RowsChunk { rows, rows_read } => {
                    chunks += 1;
                    result.as_mut().expect("rows follow the start").push_chunk(rows, rows_read);
                }
                _ => {}
            }
        }
        (result.expect("the query started").finish(), chunks, kinds_at_start)
    }

    #[test]
    fn a_streamed_result_keeps_the_types_the_database_declared_and_settles_the_rest_at_the_end() {
        let mut setup = String::from(
            "CREATE TABLE items (id INTEGER, price REAL, qty TEXT, flag TEXT, code TEXT, bought DATE);",
        );
        setup.push_str("BEGIN;");
        for index in 1..=250 {
            // The quantity looks numeric except for one stray value in the second chunk.
            let qty = if index == 150 { "n/a".to_string() } else { index.to_string() };
            let flag = if index % 2 == 0 { "yes" } else { "no" };
            setup.push_str(&format!(
                "INSERT INTO items VALUES ({index}, {index}.5, '{qty}', '{flag}', '{index:05}', '2024-01-{:02}');",
                index % 28 + 1
            ));
        }
        setup.push_str("COMMIT;");

        let (result, chunks, kinds_at_start) = run_and_assemble("SELECT * FROM items ORDER BY id", &setup);

        assert!(chunks >= 3, "250 rows arrive in several chunks, got {chunks}");
        assert_eq!(result.row_count, 250);
        assert_eq!(result.rows.len(), 250);
        // From the database: declared numeric and date columns are typed at the start; text is not.
        assert_eq!(
            kinds_at_start,
            [DataKind::Number, DataKind::Number, DataKind::Unknown, DataKind::Unknown, DataKind::Unknown, DataKind::Date]
        );
        // Once the result is complete, the unknown columns are settled from all of their values.
        let kinds: Vec<DataKind> = result.columns.iter().map(|column| column.kind).collect();
        assert_eq!(
            kinds,
            [DataKind::Number, DataKind::Number, DataKind::Text, DataKind::Boolean, DataKind::Text, DataKind::Date],
            "the stray quantity makes qty text; yes/no is boolean; 00001 is an identifier"
        );
    }
}
