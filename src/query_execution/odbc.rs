use std::sync::OnceLock;
use std::sync::mpsc;

use odbc_api::Error as OdbcError;
use odbc_api::buffers::TextRowSet;
use odbc_api::parameter::InputParameter;
use odbc_api::{ConnectionOptions, Cursor, Environment, IntoParameter};

use super::QueryExecutionFailurePolicyV1;
use super::ReportExecutionEvent;
use super::ReportExecutionUpdate;
use super::{ExecutableQuery, QueryParameter};
use crate::state::{ConnectionProfile, ResultCell, ResultColumn, ResultRow};

static ODBC_ENVIRONMENT: OnceLock<Result<Environment, String>> = OnceLock::new();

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
    if connection_profile.driver_name.trim().is_empty() {
        return Err(String::from(
            "The selected connection is missing an ODBC driver name.",
        ));
    }

    let mut parts = vec![format!("Driver={{{}}}", connection_profile.driver_name)];
    let snowflake_auth_mode = field_value(connection_profile, "snowflake_authentication_mode");

    for field in &connection_profile.fields {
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
            parts.push(format!("Authenticator={authenticator_value}"));
            continue;
        }

        if field.key == "token"
            && snowflake_auth_mode.as_deref() == Some("programmatic_access_token")
        {
            parts.push(format!("Token={}", field.value));
            continue;
        }

        let keyword = connection_keyword_for_field(&field.key);
        parts.push(format!("{keyword}={}", field.value));
    }

    Ok(parts.join(";"))
}

/// Opens an ODBC connection for a saved connection profile.
pub(crate) fn connect(
    connection_profile: &ConnectionProfile,
) -> Result<odbc_api::Connection<'static>, String> {
    connect_classified(connection_profile).map_err(|failure| failure.message)
}

/// Like `connect`, but a failure carries its cause when the ODBC error identifies it.
pub(crate) fn connect_classified(
    connection_profile: &ConnectionProfile,
) -> Result<odbc_api::Connection<'static>, super::ConnectFailure> {
    let connection_string = build_connection_string(connection_profile)?;
    let environment = odbc_environment()?;
    environment
        .connect_with_connection_string(&connection_string, ConnectionOptions::default())
        .map_err(|error| super::ConnectFailure {
            message: format!("Unable to connect: {error}"),
            kind: classify_odbc_failure_kind(&error),
        })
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
    ) {
        Ok(Some(cursor)) => read_first_text_column(cursor),
        Ok(None) => Ok(Vec::new()),
        Err(error) => Err(format!("Unable to discover schemas: {error}")),
    }
}

/// Executes a query against an existing ODBC connection.
pub(crate) fn execute_query_on_connection(
    connection: &odbc_api::Connection<'_>,
    query: &ExecutableQuery,
    sender: &mpsc::Sender<ReportExecutionEvent>,
    report_id: u64,
    execution_token: u64,
    connection_name: &str,
    query_index: usize,
) -> Result<usize, OdbcExecutionFailureV1> {
    if query.params.is_empty() {
        return match connection.execute(&query.sql, ()) {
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
    match connection.execute(&query.sql, parameters.as_slice()) {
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
            name.map(|value| ResultColumn { name: value, source: None })
                .map_err(|error| OdbcExecutionFailureV1 {
                    message: format!("Unable to decode a result column name from ODBC: {error}"),
                    failure_policy: QueryExecutionFailurePolicyV1::FailBatch,
                    kind: None,
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut columns = columns;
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
    let mut row_set = TextRowSet::for_cursor(batch_size, &mut cursor, Some(max_cell_width))
        .map_err(odbc_failure_from_error)?;
    let mut row_set_cursor = cursor
        .bind_buffer(&mut row_set)
        .map_err(odbc_failure_from_error)?;
    let mut rows_read = 0usize;

    while let Some(batch) = row_set_cursor.fetch().map_err(odbc_failure_from_error)? {
        let mut rows = Vec::with_capacity(batch.num_rows());
        for row_index in 0..batch.num_rows() {
            let mut values = Vec::with_capacity(batch.num_cols());

            for column_index in 0..batch.num_cols() {
                /*
                 * Keep SQL NULL distinct from a real text value of "NULL" so
                 * renderers can decide whether null cells should be visible or
                 * blank without corrupting the result payload.
                 */
                let value = batch
                    .at(column_index, row_index)
                    .map(|bytes| ResultCell::value(String::from_utf8_lossy(bytes).into_owned()))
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
    let mut row_set = TextRowSet::for_cursor(batch_size, &mut cursor, Some(max_cell_width))
        .map_err(|error| format!("Unable to allocate the schema result buffer: {error}"))?;
    let mut row_set_cursor = cursor
        .bind_buffer(&mut row_set)
        .map_err(|error| format!("Unable to bind the schema result buffer: {error}"))?;
    let mut values = Vec::new();

    while let Some(batch) = row_set_cursor
        .fetch()
        .map_err(|error| format!("Unable to fetch schema rows: {error}"))?
    {
        for row_index in 0..batch.num_rows() {
            if let Some(bytes) = batch.at(0, row_index) {
                let value = String::from_utf8_lossy(bytes).trim().to_string();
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

/// Maps internal connection field keys to their expected ODBC connection keywords.
fn connection_keyword_for_field(key: &str) -> &'static str {
    match key {
        "server" => "Server",
        "database" => "Database",
        "warehouse" => "Warehouse",
        "role" => "Role",
        "port" => "Port",
        "user" => "UID",
        "password" => "PWD",
        "database_file" => "Database",
        "oauth_client_id" => "OAuthClientId",
        "oauth_client_secret" => "OAuthClientSecret",
        "oauth_token_request_url" => "OAuthTokenRequestURL",
        "oauth_scope" => "OAuthScope",
        "private_key_file" => "PrivateKeyFile",
        "private_key_password" => "PrivateKeyFilePwd",
        "workload_identity_provider" => "WorkloadIdentityProvider",
        "token" => "Token",
        _ => "Unknown",
    }
}

/// Wraps an ODBC error into the failure structure expected by the query runner.
fn odbc_failure_from_error(error: OdbcError) -> OdbcExecutionFailureV1 {
    OdbcExecutionFailureV1 {
        message: format!("Unable to execute query: {error}"),
        failure_policy: classify_odbc_failure_policy(&error),
        kind: classify_odbc_failure_kind(&error),
    }
}

#[cfg(test)]
mod tests {
    use super::{build_connection_string, classify_odbc_failure_policy};
    use crate::query_execution::QueryExecutionFailurePolicyV1;
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};
    use odbc_api::Error as OdbcError;
    use odbc_api::handles::{Record, State};

    #[cfg(not(feature = "narrow"))]
    fn to_vec_sql_char(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[cfg(feature = "narrow")]
    fn to_vec_sql_char(text: &str) -> Vec<u8> {
        text.bytes().collect()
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
