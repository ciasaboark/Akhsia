use std::sync::OnceLock;
use std::sync::mpsc;

use odbc_api::Error as OdbcError;
use odbc_api::parameter::InputParameter;
use odbc_api::{
    ConnectionOptions, Cursor, DriverSpecificConnectionOptions, Environment, IntoParameter,
    SetConnectionAttributeArgs,
};

use super::QueryExecutionFailurePolicyV1;
use super::ReportExecutionEvent;
use super::ReportExecutionUpdate;
use super::QueryParameter;
use crate::formatting::DataKind;
use crate::state::{ConnectionProfile, ResultCell, ResultColumn, ResultRow};

static ODBC_ENVIRONMENT: OnceLock<Result<Environment, String>> = OnceLock::new();

/// Requests the saved access mode before the driver opens the connection.
struct AccessModeOptions {
    allow_writes: bool,
}

impl<'connection> DriverSpecificConnectionOptions<'connection> for AccessModeOptions {
    /// Supplies the standard ODBC access-mode attribute without borrowing any memory.
    fn attributes(&self) -> impl Iterator<Item = SetConnectionAttributeArgs<'connection>> {
        // SQL_MODE_READ_WRITE is 0 and SQL_MODE_READ_ONLY is 1. ODBC interprets
        // ValuePtr as an integer for this attribute, rather than dereferencing it.
        let mode = usize::from(!self.allow_writes);
        // Safety: ACCESS_MODE is a standard integer-valued ODBC attribute. The
        // encoded value is one of its two valid modes and references no memory.
        std::iter::once(unsafe {
            SetConnectionAttributeArgs::new(
                odbc_api::sys::ConnectionAttribute::ACCESS_MODE,
                mode as odbc_api::sys::Pointer,
                0,
            )
        })
    }
}

/// Describes a query failure reported by the ODBC layer.
#[derive(Debug)]
pub(crate) struct OdbcExecutionFailureV1 {
    /// Human-readable error message shown to the user.
    pub(crate) message: String,
    /// Policy describing whether later queries in the current batch should fail too.
    pub(crate) failure_policy: QueryExecutionFailurePolicyV1,
    /// What the failure is known to be, when the ODBC error identifies it.
    pub(crate) kind: Option<crate::state::FailureKind>,
}

/// Builds a DSN-less ODBC connection string from the saved connection profile.
pub(crate) fn build_connection_string(
    connection_profile: &ConnectionProfile,
) -> Result<String, String> {
    // A connection being tested may not be saved yet, so its secrets are told of here too.
    crate::connection_storage::remember_connections(std::slice::from_ref(connection_profile));
    if connection_profile.driver_name.trim().is_empty() {
        return Err(String::from(
            "The selected connection is missing an ODBC driver name.",
        ));
    }

    // Runtime enforcement is independent of the editor: imported or manually
    // edited custom fields cannot override main-panel settings or access mode.
    let panel_keywords = crate::ui::main_panel_odbc_keywords(&connection_profile.driver_name, &connection_profile.fields);
    let fields = crate::odbc_properties::runtime_fields(&connection_profile.fields, &panel_keywords);
    crate::odbc_properties::validate_fields(&fields)?;
    if connection_profile.driver_name.contains('\0') {
        return Err(String::from("The ODBC driver name cannot contain NUL characters."));
    }
    let mut parts = vec![format!("Driver={{{}}}", connection_profile.driver_name.replace('}', "}}"))];
    let snowflake_auth_mode = field_value(connection_profile, "snowflake_authentication_mode");

    for field in &fields {
        if let Some(keyword) = crate::odbc_properties::property_keyword(field) {
            // Literal driver keywords retain their case. Empty values are
            // intentional overrides, unlike untouched optional known fields.
            parts.push(format!("{keyword}={}", crate::odbc_properties::escape_value(&field.value)));
            continue;
        }
        if field.value.trim().is_empty() || field.key == "okta_url" {
            continue;
        }

        if field.key == "snowflake_authentication_mode" {
            let authenticator_value = if field.value == "okta" {
                field_value(connection_profile, "okta_url").ok_or_else(|| {
                    String::from("The selected Snowflake connection is missing its Okta URL.")
                })?
            } else {
                field.value.clone()
            };
            parts.push(format!("Authenticator={}", crate::odbc_properties::escape_value(&authenticator_value)));
            continue;
        }

        if field.key == "token"
            && snowflake_auth_mode.as_deref() == Some("programmatic_access_token")
        {
            parts.push(format!("Token={}", crate::odbc_properties::escape_value(&field.value)));
            continue;
        }

        let keyword = crate::odbc_properties::known_keyword(&field.key)
            .expect("Known connection fields have a driver keyword");
        parts.push(format!("{keyword}={}", crate::odbc_properties::escape_value(&field.value)));
    }

    Ok(parts.join(";"))
}

/// Opens an ODBC connection for a saved connection profile.
fn connect(
    connection_profile: &ConnectionProfile,
) -> Result<odbc_api::Connection<'static>, String> {
    connect_classified(connection_profile).map_err(|failure| failure.message)
}

/// Like `connect`, but a failure carries its cause when the ODBC error identifies it.
pub(super) fn connect_classified(
    connection_profile: &ConnectionProfile,
) -> Result<odbc_api::Connection<'static>, super::ConnectFailure> {
    let connection_string = build_connection_string(connection_profile)?;
    let environment = odbc_environment()?;
    // Safety: These options contain only the standard SQL_ATTR_ACCESS_MODE
    // attribute and an immediate integer value. Setting it before connecting
    // supports drivers which cannot change access mode on an open connection.
    unsafe {
        environment.connect_with_connection_string_and_driver_specific_options(
            &connection_string,
            ConnectionOptions::default(),
            AccessModeOptions {
                allow_writes: connection_profile.allow_writes,
            },
        )
    }
    .map_err(|error| super::ConnectFailure {
        message: format!("Unable to connect: {error}"),
        kind: classify_odbc_failure_kind(&error),
    })
}

/// Opens an isolated test session with a native login timeout, then verifies
/// driver/database metadata. No report SQL or write probe is ever executed.
pub(super) fn test_connection(profile: &ConnectionProfile, timeout: std::time::Duration) -> Result<(), String> {
    let connection = open_within(profile, timeout)?.map_err(connection_test_error)?;
    connection.database_management_system_name().map(|_| ()).map_err(connection_test_error)
}

/// Opens a session of its own, with a native login timeout. The outer error is one of the profile's settings, and the
/// inner one is the driver's.
pub(super) fn open_within(profile: &ConnectionProfile, timeout: std::time::Duration) -> Result<Result<odbc_api::Connection<'static>, OdbcError>, String> {
    let connection_string = build_connection_string(profile)?;
    let environment = odbc_environment()?;
    // Safety: Only the standard integer-valued access-mode attribute is applied,
    // exactly as in the regular connection path; no borrowed attribute memory.
    Ok(unsafe {
        environment.connect_with_connection_string_and_driver_specific_options(
            &connection_string,
            ConnectionOptions { login_timeout_sec: Some(timeout.as_secs().clamp(1, u32::MAX as u64) as u32),
                ..ConnectionOptions::default() },
            AccessModeOptions { allow_writes: profile.allow_writes },
        )
    })
}

/// Gives useful failure categories without displaying raw driver diagnostics,
/// which can echo passwords, tokens, or entire connection strings.
fn connection_test_error(error: OdbcError) -> String {
    match error {
        OdbcError::Diagnostics { record, .. } => {
            let state = record.state.as_str();
            match state {
                "28000" => String::from("Authentication failed. Check the credentials or sign-in method."),
                "HYT00" | "HYT01" => String::from("The connection test timed out."),
                "IM002" | "IM003" => String::from("The selected ODBC driver could not be found or loaded."),
                "HYC00" | "HY092" => String::from("The driver does not support one of the requested connection options."),
                _ if state.starts_with("08") => String::from("The database could not be reached. Check the server, network connection, or VPN."),
                _ => format!("The ODBC driver could not complete the test (SQLSTATE {state}). Check the connection settings and driver configuration."),
            }
        }
        _ => String::from("The ODBC driver could not complete the connection test. Check the connection settings and driver configuration."),
    }
}

/// Names the cause of an ODBC failure when its SQLSTATE says so.
///
/// Class `08` is a connection exception (the server could not be reached, or the link failed),
/// and `HYT00` and `HYT01` are timeouts. Anything else is left without a kind.
pub(crate) fn classify_odbc_failure_kind(error: &OdbcError) -> Option<crate::state::FailureKind> {
    match error {
        OdbcError::Diagnostics { record, .. } => {
            let state = record.state.as_str();
            (state.starts_with("08") || state == "HYT00" || state == "HYT01")
                .then_some(crate::state::FailureKind::Network)
        }
        _ => None,
    }
}

/// Attempts to discover schemas for ODBC drivers that have a known metadata query.
pub(crate) fn discover_schema_names(
    connection_profile: &ConnectionProfile,
) -> Result<Vec<String>, String> {
    if !connection_profile
        .driver_name
        .to_ascii_lowercase()
        .contains("snowflake")
    {
        return Ok(Vec::new());
    }

    /*
     * Snowflake exposes schemas through INFORMATION_SCHEMA for the selected
     * database. The connection profile already carries Database=..., so this
     * avoids issuing a separate USE statement, which some ODBC paths reject.
     */
    let connection = connect(connection_profile)?;
    match connection.execute(
        "select schema_name from information_schema.schemata order by schema_name",
        (),
        None,
    ) {
        Ok(Some(cursor)) => read_first_text_column(cursor),
        Ok(None) => Ok(Vec::new()),
        Err(error) => Err(format!("Unable to discover schemas: {error}")),
    }
}

/// Executes a query against an existing ODBC connection.
pub(super) fn execute_query_on_connection(
    connection: &odbc_api::Connection<'_>,
    query: &super::ApprovedQuery,
    sender: &mpsc::Sender<ReportExecutionEvent>,
    report_id: u64,
    execution_token: u64,
    connection_name: &str,
    query_index: usize,
) -> Result<usize, OdbcExecutionFailureV1> {
    let approval = query;
    if approval.is_cancelled() { return Ok(0); }
    let query = approval.query();
    if query.params.is_empty() {
        return match connection.execute(&query.sql, (), None) {
            Ok(Some(cursor)) => read_result_set(
                cursor,
                sender,
                report_id,
                execution_token,
                connection_name,
                query_index,
                &query.sql,
            ),
            Ok(None) => Ok(0),
            Err(error) => Err(odbc_failure_from_error(error)),
        };
    }

    let parameters =
        odbc_parameter_values(&query.params).map_err(|message| OdbcExecutionFailureV1 {
            message,
            failure_policy: QueryExecutionFailurePolicyV1::FailBatch,
            kind: None,
        })?;
    if approval.is_cancelled() { return Ok(0); }
    match connection.execute(&query.sql, parameters.as_slice(), None) {
        Ok(Some(cursor)) => read_result_set(
            cursor,
            sender,
            report_id,
            execution_token,
            connection_name,
            query_index,
            &query.sql,
        ),
        Ok(None) => Ok(0),
        Err(error) => Err(odbc_failure_from_error(error)),
    }
}

/// Classifies an ODBC error as query-local or batch-fatal.
pub(crate) fn classify_odbc_failure_policy(error: &OdbcError) -> QueryExecutionFailurePolicyV1 {
    match error {
        OdbcError::Diagnostics { record, .. } if record.state.as_str().starts_with("42") => {
            QueryExecutionFailurePolicyV1::FailOnlyThisQuery
        }
        _ => QueryExecutionFailurePolicyV1::FailBatch,
    }
}

/// Returns the process-wide ODBC environment used by stateful ODBC sessions.
fn odbc_environment() -> Result<&'static Environment, String> {
    /*
     * ODBC connections borrow their Environment. Keeping one process-wide
     * environment avoids self-referential worker structs while still letting
     * individual connection workers own and drop their database handles.
     */
    ODBC_ENVIRONMENT
        .get_or_init(|| {
            Environment::new().map_err(|error| format!("Unable to initialize ODBC: {error}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Converts generic prompt parameters into ODBC bindable input parameters.
fn odbc_parameter_values(
    params: &[QueryParameter],
) -> Result<Vec<Box<dyn InputParameter>>, String> {
    params
        .iter()
        .map(|param| match param {
            QueryParameter::Text(value) => {
                Ok(Box::new(value.clone().into_parameter()) as Box<dyn InputParameter>)
            }
            QueryParameter::Number(value) => odbc_number_parameter_value(value),
        })
        .collect()
}

/// Parses one number prompt into the most specific ODBC numeric parameter available.
fn odbc_number_parameter_value(value: &str) -> Result<Box<dyn InputParameter>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(String::from(
            "Unable to bind an empty value for a numeric prompt.",
        ));
    }

    /*
     * Keep integers as i64 where possible and use f64 for decimal/scientific
     * notation. The ODBC driver can then convert those native values into the
     * target SQL type implied by the statement.
     */
    if !trimmed.contains(['.', 'e', 'E'])
        && let Ok(value) = trimmed.parse::<i64>()
    {
        return Ok(Box::new(value) as Box<dyn InputParameter>);
    }

    trimmed
        .parse::<f64>()
        .map(|value| Box::new(value) as Box<dyn InputParameter>)
        .map_err(|_| format!("Unable to bind numeric prompt value '{trimmed}' as a number."))
}

/// Reads the ODBC cursor in batches so the UI can show incremental progress.
fn read_result_set(
    mut cursor: impl Cursor,
    sender: &mpsc::Sender<ReportExecutionEvent>,
    report_id: u64,
    execution_token: u64,
    connection_name: &str,
    query_index: usize,
    sql: &str,
) -> Result<usize, OdbcExecutionFailureV1> {
    let batch_size = 100;
    let max_cell_width = 4096;
    let column_names = cursor.column_names().map_err(odbc_failure_from_error)?;
    let columns = column_names
        .into_iter()
        .map(|name| {
            name.map(|value| ResultColumn::new(value, None))
                .map_err(|error| OdbcExecutionFailureV1 {
                    message: format!("Unable to decode a result column name from ODBC: {error}"),
                    failure_policy: QueryExecutionFailurePolicyV1::FailBatch,
                    kind: None,
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut columns = columns;
    for (index, column) in columns.iter_mut().enumerate() {
        if let Ok(data_type) = cursor.col_data_type(index as u16 + 1) {
            column.kind = data_kind_from_odbc(data_type);
        }
    }
    super::select_sources::annotate_result_columns(&mut columns, sql);
    let _ = sender.send(ReportExecutionEvent {
        report_id,
        execution_token,
        connection_name: connection_name.to_string(),
        query_index,
        update: ReportExecutionUpdate::Started {
            columns: columns.clone(),
        },
    });
    let mut row_set = super::odbc_text::buffer(&mut cursor, batch_size, max_cell_width)
        .map_err(|message| OdbcExecutionFailureV1 {
            message, failure_policy: QueryExecutionFailurePolicyV1::FailBatch, kind: None,
        })?;
    let mut row_set_cursor = cursor
        .bind_buffer(&mut row_set)
        .map_err(odbc_failure_from_error)?;
    let mut rows_read = 0usize;

    while let Some(batch) = row_set_cursor.fetch_with_truncation_check(true).map_err(odbc_failure_from_error)? {
        let mut rows = Vec::with_capacity(batch.num_rows());
        for row_index in 0..batch.num_rows() {
            let mut values = Vec::with_capacity(batch.num_cols());

            for column_index in 0..batch.num_cols() {
                /*
                 * Keep SQL NULL distinct from a real text value of "NULL" so
                 * renderers can decide whether null cells should be visible or
                 * blank without corrupting the result payload.
                 */
                let value = super::odbc_text::value(batch, column_index, row_index)
                    .map_err(|message| OdbcExecutionFailureV1 {
                        message, failure_policy: QueryExecutionFailurePolicyV1::FailBatch, kind: None,
                    })?
                    .map(ResultCell::value)
                    .unwrap_or_else(ResultCell::null);
                values.push(value);
            }

            rows.push(ResultRow { values });
        }

        rows_read += rows.len();
        let _ = sender.send(ReportExecutionEvent {
            report_id,
            execution_token,
            connection_name: connection_name.to_string(),
            query_index,
            update: ReportExecutionUpdate::RowsChunk { rows, rows_read },
        });
    }

    Ok(rows_read)
}

/// Reads the first text column from a small metadata query.
fn read_first_text_column(mut cursor: impl Cursor) -> Result<Vec<String>, String> {
    let batch_size = 100;
    let max_cell_width = 1024;
    let mut row_set = super::odbc_text::buffer(&mut cursor, batch_size, max_cell_width)?;
    let mut row_set_cursor = cursor
        .bind_buffer(&mut row_set)
        .map_err(|error| format!("Unable to bind the schema result buffer: {error}"))?;
    let mut values = Vec::new();

    while let Some(batch) = row_set_cursor
        .fetch_with_truncation_check(true)
        .map_err(|error| format!("Unable to fetch schema rows: {error}"))?
    {
        for row_index in 0..batch.num_rows() {
            if let Some(text) = super::odbc_text::value(batch, 0, row_index)? {
                let value = text.trim().to_string();
                if !value.is_empty() {
                    values.push(value);
                }
            }
        }
    }

    values.sort_by_key(|value| value.to_ascii_lowercase());
    values.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
    Ok(values)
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

/// Wraps an ODBC error into the failure structure expected by the query runner.
fn odbc_failure_from_error(error: OdbcError) -> OdbcExecutionFailureV1 {
    OdbcExecutionFailureV1 {
        message: format!("Unable to execute query: {error}"),
        failure_policy: classify_odbc_failure_policy(&error),
        kind: classify_odbc_failure_kind(&error),
    }
}

/// Maps the type an ODBC driver reports for a column to a value kind.
fn data_kind_from_odbc(data_type: odbc_api::DataType) -> DataKind {
    use odbc_api::DataType;
    match data_type {
        DataType::Numeric { .. }
        | DataType::Decimal { .. }
        | DataType::Integer
        | DataType::SmallInt
        | DataType::Float { .. }
        | DataType::Real
        | DataType::Double
        | DataType::BigInt
        | DataType::TinyInt => DataKind::Number,
        DataType::Bit => DataKind::Boolean,
        DataType::Date => DataKind::Date,
        DataType::Time { .. } => DataKind::Time,
        DataType::Timestamp { .. } => DataKind::DateTime,
        DataType::Char { .. }
        | DataType::WChar { .. }
        | DataType::Varchar { .. }
        | DataType::WVarchar { .. }
        | DataType::LongVarchar { .. }
        | DataType::WLongVarchar { .. } => DataKind::Text,
        DataType::Unknown
        | DataType::LongVarbinary { .. }
        | DataType::Varbinary { .. }
        | DataType::Binary { .. }
        | DataType::Other { .. } => DataKind::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::data_kind_from_odbc;
    use crate::formatting::DataKind;
    use odbc_api::DataType;

    #[test]
    fn driver_column_types_map_to_value_kinds() {
        assert_eq!(data_kind_from_odbc(DataType::Integer), DataKind::Number);
        assert_eq!(data_kind_from_odbc(DataType::Decimal { precision: 10, scale: 2 }), DataKind::Number);
        assert_eq!(data_kind_from_odbc(DataType::Double), DataKind::Number);
        assert_eq!(data_kind_from_odbc(DataType::Bit), DataKind::Boolean);
        assert_eq!(data_kind_from_odbc(DataType::Date), DataKind::Date);
        assert_eq!(data_kind_from_odbc(DataType::Time { precision: 0 }), DataKind::Time);
        assert_eq!(data_kind_from_odbc(DataType::Timestamp { precision: 3 }), DataKind::DateTime);
        assert_eq!(data_kind_from_odbc(DataType::Varchar { length: None }), DataKind::Text);
        assert_eq!(data_kind_from_odbc(DataType::Binary { length: None }), DataKind::Unknown);
        assert_eq!(data_kind_from_odbc(DataType::Unknown), DataKind::Unknown);
    }

    /// Driver diagnostics may echo credentials; test feedback must contain only safe categories.
    #[test]
    fn connection_test_errors_never_echo_driver_credentials() {
        for state in [*b"28000", *b"08001", *b"HY000", *b"HYT00"] {
            let error = diagnostic_error(state, "Driver rejected token=super-secret-credential");
            let message = super::connection_test_error(error);
            assert!(!message.contains("super-secret-credential"));
            assert!(!message.contains("token="));
            assert!(!message.is_empty(), "The user must still get actionable failure feedback.");
        }
    }
    /// Opt-in live smoke test: opens a saved noninteractive OAuth profile in both access modes.
    /// It runs SELECT 1 only, never writes data, changes settings, or launches browser login.
    #[test]
    #[ignore = "Requires AKHSIA_LIVE_ODBC_SMOKE=1 and a valid saved Snowflake OAuth profile"]
    fn live_odbc_access_mode_smoke() {
        assert_eq!(std::env::var("AKHSIA_LIVE_ODBC_SMOKE").as_deref(), Ok("1"));
        let preferences = crate::app_settings::PreferenceStore::open().unwrap();
        let mut profile = preferences.settings().connection_profiles.iter().find(|profile| {
            profile.driver_name.to_ascii_lowercase().contains("snowflake")
                && profile.fields.iter().any(|field| field.key == "snowflake_authentication_mode" && field.value == "oauth")
                && profile.fields.iter().any(|field| field.key == "token" && !field.value.is_empty())
        }).expect("A saved noninteractive Snowflake OAuth profile is required.").clone();
        let manager = crate::query_execution::ConnectionManager::default();
        for allow_writes in [false, true] {
            profile.allow_writes = allow_writes;
            let result = manager.connect(profile.clone()).recv_timeout(std::time::Duration::from_secs(20))
                .expect("Live ODBC connection timed out; driver details are omitted to protect credentials.");
            if let Err(message) = result {
                // Do not print a raw driver diagnostic: drivers can echo
                // connection attributes, including OAuth tokens, in errors.
                let lower = message.to_ascii_lowercase();
                let category = if lower.contains("oauth") || lower.contains("token") || lower.contains("authentication") {
                    "authentication/token rejected"
                } else if lower.contains("timeout") || lower.contains("network") || lower.contains("resolve") {
                    "network/connection unavailable"
                } else { "driver rejected connection or connection attributes" };
                panic!("Live ODBC smoke failed (allow_writes={allow_writes}): {category}; details redacted.");
            }
            let query = crate::query_execution::ApprovedQuery::read_only(
                crate::query_execution::ExecutableQuery { sql: String::from("SELECT 1"), params: Vec::new() },
                "Generic SQL",
            ).unwrap();
            let events = manager.enqueue_report_execution(1, 1, String::from("Live ODBC smoke"), 0, profile.clone(), query);
            let mut saw_one = false;
            loop {
                let event = events.recv_timeout(std::time::Duration::from_secs(20)).expect("SELECT 1 timed out.");
                match event.update {
                    crate::query_execution::ReportExecutionUpdate::RowsChunk { rows, .. } => {
                        saw_one |= rows.iter().any(|row| row.values.first().is_some_and(|cell| cell.text.as_deref() == Some("1")));
                    }
                    crate::query_execution::ReportExecutionUpdate::Succeeded { .. } => break,
                    crate::query_execution::ReportExecutionUpdate::Failed { .. } => panic!("SELECT 1 failed; diagnostic redacted."),
                    crate::query_execution::ReportExecutionUpdate::QueryCancelled => panic!("Live smoke query unexpectedly cancelled."),
                    _ => {}
                }
            }
            assert!(saw_one, "Both access modes must return the SELECT 1 result.");
            manager.retire_connection(profile.id);
            manager.sync_profiles(&[profile.clone()]);
        }
    }

    /// Exercises both requested access modes against disposable data. ODBC
    /// permits drivers to accept read-only mode without enforcing it, so record
    /// that behavior separately from the application's unsafe-SQL review gate.
    /// Kept opt-in because development machines need not have this driver installed.
    #[test]
    #[ignore = "Requires the SQLite3 ODBC driver (libsqliteodbc)"]
    fn live_sqlite_odbc_access_mode_smoke() {
        let directory = std::env::temp_dir().join(format!("akhsia-odbc-smoke-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("test.sqlite");
        let observer = rusqlite::Connection::open(&path).unwrap();
        observer.execute_batch("CREATE TABLE entries(value INTEGER); INSERT INTO entries VALUES(1)").unwrap();
        let mut profile = snowflake_profile();
        profile.name = String::from("Temporary SQLite ODBC test");
        profile.driver_name = String::from("SQLite3");
        profile.supports_schemas = false;
        profile.fields = vec![raw_property("database", path.to_str().unwrap()),
            raw_property("odbc_property:Database", "/nonexistent/advanced-override.sqlite"),
            raw_property("odbc_property:Timeout", "1000")];
        let mut read_only_enforced = false;

        // The real probe must use the runtime filter too: an advanced Database
        // override would otherwise point at an invalid file and break this test.
        for allow_writes in [false, true] {
            profile.allow_writes = allow_writes;
            super::test_connection(&profile, std::time::Duration::from_secs(5)).unwrap();
            let connection = super::connect_classified(&profile).unwrap();
            let (sender, receiver) = std::sync::mpsc::channel();
            let read = super::super::ApprovedQuery::read_only(super::super::ExecutableQuery {
                sql: String::from("SELECT value FROM entries"), params: Vec::new(),
            }, "Generic SQL").unwrap();
            assert_eq!(super::execute_query_on_connection(&connection, &read, &sender, 1, 1, &profile.name, 0).unwrap(), 1);
            assert!(receiver.try_iter().any(|event| matches!(event.update,
                super::super::ReportExecutionUpdate::RowsChunk { ref rows, .. }
                    if rows.iter().any(|row| row.values[0].text.as_deref() == Some("1")))));

            // These intentional writes are confined to our temporary fixture.
            // Test-only approval bypasses GTK consent so this specifically tests
            // the driver's enforcement of the application's access-mode flag.
            let write = super::super::ApprovedQuery::for_test(super::super::ExecutableQuery {
                sql: String::from("INSERT INTO entries VALUES(2)"), params: Vec::new(),
            });
            let result = super::execute_query_on_connection(&connection, &write, &sender, 1, 1, &profile.name, 0);
            if allow_writes {
                result.unwrap();
                println!("Write-enabled mode: INSERT succeeded.");
            } else {
                read_only_enforced = result.is_err();
                println!("Read-only mode: INSERT blocked={read_only_enforced}.");
                // Restore the disposable fixture even when this driver ignores
                // access mode, so we can still exercise the write-enabled path.
                if !read_only_enforced {
                    observer.execute("DELETE FROM entries WHERE value = 2", []).unwrap();
                }
                assert_eq!(observer.query_row("SELECT count(*) FROM entries", [], |row| row.get::<_, i64>(0)).unwrap(), 1);
            }
        }
        assert_eq!(observer.query_row("SELECT count(*) FROM entries", [], |row| row.get::<_, i64>(0)).unwrap(), 2);
        drop(observer);
        println!("SQLite ODBC modes requested successfully; read-only enforced={read_only_enforced}; fixture: {}", path.display());
    }

    /// Creates an intentionally unvalidated stored field to exercise the runtime boundary.
    fn raw_property(key: &str, value: &str) -> crate::state::ConnectionFieldValue {
        crate::state::ConnectionFieldValue { key: key.to_string(), label: key.to_string(), value: value.to_string(),
            required: false, mask_in_ui: false, exclude_from_export: false }
    }

    /// Imported or tampered advanced properties must never reach the driver as overrides.
    #[test]
    fn runtime_connection_string_strips_advanced_overrides_of_main_settings() {
        let mut profile = snowflake_profile();
        // Place the malicious properties before the main fields and vary case
        // and aliases. Driver behavior for repeated keys must not matter.
        let mut fields = Vec::new();
        for key in ["Server", "HOST", "database", "WAREHOUSE", "Authenticator",
            "Driver", "DSN", "FileDSN", "SaveFile", "ReadOnly", "Access_Mode", "Mode"] {
            fields.push(raw_property(&format!("odbc_property:{key}"), "OVERRIDE_MUST_NOT_REACH_DRIVER"));
        }
        fields.extend(profile.fields);
        fields.push(raw_property("odbc_property:Server", "OVERRIDE_MUST_NOT_REACH_DRIVER"));
        fields.push(raw_property("odbc_property:VendorOption", "literal;Server=untrusted} "));
        profile.fields = fields;
        for allow_writes in [false, true] {
            profile.allow_writes = allow_writes;
            let connection = build_connection_string(&profile).unwrap();
            assert!(!connection.contains("OVERRIDE_MUST_NOT_REACH_DRIVER"));
            assert!(connection.starts_with("Driver={SnowflakeDSIIDriver};"));
            assert!(connection.contains("Server=xy12345.snowflakecomputing.com"));
            assert!(connection.contains("Authenticator=externalbrowser"));
            assert!(connection.contains("VendorOption={literal;Server=untrusted}} }"),
                "A semicolon inside a property value must stay inside that single attribute.");
            assert!(!connection.contains("ReadOnly="));
        }
    }

    /// Validation must cover every actual known keyword, not just server and credentials.
    #[test]
    fn runtime_connection_string_keeps_all_known_panel_fields_authoritative() {
        let mut profile = snowflake_profile();
        profile.fields.clear();
        for key in ["server", "database", "warehouse", "role", "port", "user", "password",
            "oauth_client_id", "oauth_client_secret", "oauth_token_request_url", "oauth_scope",
            "private_key_file", "private_key_password", "workload_identity_provider", "token"] {
            let keyword = crate::odbc_properties::known_keyword(key).unwrap();
            // Empty main values are deliberate; advanced properties must not fill them in.
            profile.fields.push(raw_property(&format!("odbc_property:{}", keyword.to_uppercase()), "forbidden"));
            profile.fields.push(raw_property(key, ""));
        }
        assert_eq!(build_connection_string(&profile).unwrap(), "Driver={SnowflakeDSIIDriver}");
    }

    /// Literal property names and empty values must survive connection-string preparation.
    #[test]
    fn runtime_connection_string_preserves_custom_keywords_and_empty_values() {
        let mut profile = snowflake_profile();
        profile.fields.push(raw_property("odbc_property:Vendor.MixedCase", ""));
        profile.fields.push(raw_property("odbc_property:VendorPassword", " leading;value} "));
        let connection = build_connection_string(&profile).unwrap();
        assert!(connection.contains("Vendor.MixedCase="));
        assert!(connection.contains("VendorPassword={ leading;value}} }"));
        assert!(!connection.contains("Unknown="));
    }
    use super::{build_connection_string, classify_odbc_failure_policy};
    use crate::query_execution::QueryExecutionFailurePolicyV1;
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};
    use odbc_api::Error as OdbcError;
    use odbc_api::handles::{Record, State};

    /// Encodes synthetic diagnostics using the dependency's default platform encoding.
    #[cfg(target_os = "windows")]
    fn to_vec_sql_char(text: &str) -> Vec<odbc_api::handles::SqlChar> {
        text.encode_utf16().collect()
    }

    /// Encodes synthetic diagnostics using the dependency's default platform encoding.
    #[cfg(not(target_os = "windows"))]
    fn to_vec_sql_char(text: &str) -> Vec<odbc_api::handles::SqlChar> {
        text.bytes().collect()
    }

    /// Checks the integer-valued FFI arguments without needing a live database.
    #[test]
    fn access_mode_attributes_encode_standard_odbc_modes() {
        use odbc_api::DriverSpecificConnectionOptions;

        /*
         * This is the boundary where a Rust boolean becomes an ODBC integer
         * encoded as a pointer. Check both directions against the documented
         * ODBC values so a reversal cannot silently enable writes by default.
         */
        for (allow_writes, expected_mode) in [(false, 1usize), (true, 0usize)] {
            let options = super::AccessModeOptions { allow_writes };
            let attributes: Vec<_> = options.attributes().collect();
            assert_eq!(
                attributes.len(), 1,
                "Access mode should supply exactly one connection attribute."
            );
            assert_eq!(
                attributes[0].attribute(),
                odbc_api::sys::ConnectionAttribute::ACCESS_MODE
            );
            assert_eq!(
                attributes[0].value() as usize, expected_mode,
                "Read-only must encode SQL_MODE_READ_ONLY (1), and writes SQL_MODE_READ_WRITE (0)."
            );
            assert_eq!(
                attributes[0].string_length(), 0,
                "The standard integer-valued attribute does not reference a string or buffer."
            );
        }
    }

    /// Builds a representative Snowflake profile that includes common fields.
    fn snowflake_profile() -> ConnectionProfile {
        ConnectionProfile {
            id: 1,
            name: String::from("Reporting"),
            description: None,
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
                    key: String::from("snowflake_authentication_mode"),
                    label: String::from("Authentication Mode"),
                    value: String::from("externalbrowser"),
                    required: true,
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

    #[test]
    fn connection_string_uses_authenticator_keyword_for_snowflake_mode() {
        let connection_string = build_connection_string(&snowflake_profile())
            .expect("Snowflake test profile should produce a valid ODBC connection string.");

        /*
         * Snowflake stores the selected mode under an app-specific field key,
         * so this test ensures the runtime connection builder translates that
         * value back into the real ODBC Authenticator keyword.
         */
        assert!(
            connection_string.contains("Authenticator=externalbrowser"),
            "Expected the generated ODBC connection string to include the Snowflake authenticator mode."
        );
    }

    /// Builds a synthetic ODBC diagnostics error for helper tests.
    fn diagnostic_error(state: [u8; 5], message: &str) -> OdbcError {
        OdbcError::Diagnostics {
            record: Record {
                state: State(state),
                native_error: 0,
                message: to_vec_sql_char(message),
            },
            function: "SQLExecDirect",
        }
    }

    #[test]
    fn connection_failures_are_named_from_the_sqlstate_not_the_message() {
        use super::classify_odbc_failure_kind;
        use crate::state::FailureKind;
        for state in [*b"08001", *b"08S01", *b"08004", *b"HYT00", *b"HYT01"] {
            assert_eq!(
                classify_odbc_failure_kind(&diagnostic_error(state, "any text at all")),
                Some(FailureKind::Network),
                "{}",
                String::from_utf8_lossy(&state)
            );
        }
        // Generic and SQL errors are not diagnosed, whatever their text says.
        for state in [*b"HY000", *b"42000", *b"28000"] {
            assert_eq!(classify_odbc_failure_kind(&diagnostic_error(state, "Could not resolve hostname")), None);
        }
    }

    #[test]
    fn classify_odbc_failure_policy_fails_closed_when_severity_is_unknown() {
        let error = diagnostic_error(*b"HY000", "General failure");

        assert_eq!(
            classify_odbc_failure_policy(&error),
            QueryExecutionFailurePolicyV1::FailBatch,
            "Ambiguous ODBC diagnostics should fail closed so the rest of the batch does not keep running on an unknown failure."
        );
    }

    #[test]
    fn classify_odbc_failure_policy_treats_syntax_errors_as_query_local() {
        let error = diagnostic_error(*b"42000", "Syntax error");

        assert_eq!(
            classify_odbc_failure_policy(&error),
            QueryExecutionFailurePolicyV1::FailOnlyThisQuery,
            "SQL syntax errors should stay query-local so later statements in the same batch can continue."
        );
    }
}
