use crate::state::{ConnectionProfile, ResultColumn, ResultRow};

mod approval;
mod batch;
mod connection_manager;
pub(crate) mod connection_test;
pub(crate) mod odbc;
mod odbc_structure;
mod odbc_text;
mod parameters;
mod schedule;
pub(crate) mod select_sources;
pub(crate) mod sqlite;
pub(crate) mod structure;

pub(crate) use approval::{ApprovedQuery, QueryCancellation};
pub(crate) use batch::{
    DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION, QueryExecutionBatchViewModelV1,
    QueryExecutionConnectionSectionV1, QueryExecutionConnectionStatusV1, QueryExecutionQueryRowV1,
    QueryExecutionQueryStatusV1, truncate_connection_and_query_label,
};
pub(crate) use connection_manager::{ConnectionManager, NamesError};
pub(crate) use connection_test::test_connection;
pub(crate) use parameters::{
    ExecutableQuery, QueryParameter, build_executable_query, build_executable_query_for_query,
};
pub(crate) use schedule::{initial_query_execution_order, refresh_query_execution_order};

/// Describes whether one query failure should stop only the current query or the rest of its batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QueryExecutionFailurePolicyV1 {
    /// Fail only the current query and allow later queries in the same batch to continue.
    FailOnlyThisQuery,
    /// Fail the remainder of the current batch.
    FailBatch,
}

/// A failure to open a connection, with the cause when the connection layer identifies it.
#[derive(Clone, Debug)]
pub(crate) struct ConnectFailure {
    /// User-facing failure text.
    pub(crate) message: String,
    /// What the failure is known to be, from a structured source rather than from the text.
    pub(crate) kind: Option<crate::state::FailureKind>,
}

impl From<String> for ConnectFailure {
    fn from(message: String) -> Self {
        Self {
            message,
            kind: None,
        }
    }
}

/// Carries one worker-thread update for an in-flight report execution.
#[derive(Debug)]
pub(crate) struct ReportExecutionEvent {
    /// Stable report identifier receiving the execution update.
    pub(crate) report_id: u64,
    /// Execution token used to discard stale background results.
    pub(crate) execution_token: u64,
    /// Database connection name for this query.
    pub(crate) connection_name: String,
    /// Query index within the report.
    pub(crate) query_index: usize,
    /// Concrete update payload produced by the worker.
    pub(crate) update: ReportExecutionUpdate,
}

/// Describes one progress or completion update from the query runner.
#[derive(Debug)]
pub(crate) enum ReportExecutionUpdate {
    /// Reports the initial connection step before the query begins.
    Connecting {
        /// User-facing host or target being contacted.
        host: String,
    },
    /// Reports the discovered result columns before row streaming begins.
    Started {
        /// Ordered result columns returned by the database.
        columns: Vec<ResultColumn>,
    },
    /// Reports one chunk of rows while the result set is streaming.
    RowsChunk {
        /// New rows fetched since the previous update.
        rows: Vec<ResultRow>,
        /// Number of rows materialized so far.
        rows_read: usize,
    },
    /// Reports a successful query completion.
    Succeeded {
        /// User-facing host or target that served the query.
        host: String,
        /// Total number of fetched rows.
        row_count: usize,
        /// Execution duration for footer and future diagnostics.
        duration_ms: u64,
    },
    /// Reports a fatal execution failure.
    Failed {
        /// User-facing host or target involved in the failure.
        host: String,
        /// User-facing failure text.
        message: String,
        /// Policy telling the app whether later queued queries in this batch must fail too.
        failure_policy: QueryExecutionFailurePolicyV1,
        /// What the failure is known to be, when its source identifies it.
        kind: Option<crate::state::FailureKind>,
    },
    /// Reports that the query was cancelled without treating it as a report error.
    QueryCancelled,
}

impl ReportExecutionUpdate {
    /// Whether the query goes on after this update, so that nothing but its progress has changed.
    pub(crate) fn is_only_progress(&self) -> bool {
        matches!(self, Self::Connecting { .. } | Self::Started { .. } | Self::RowsChunk { .. })
    }
}

/// Returns the user-facing host label shown in progress and error overlays.
pub(crate) fn connection_target_label(connection_profile: &ConnectionProfile) -> String {
    field_value(connection_profile, "server")
        .or_else(|| field_value(connection_profile, "database_file"))
        .unwrap_or_else(|| connection_profile.name.clone())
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

/// Establishes the actual backend dialect for safety preflight, independent of editor metadata.
pub(crate) fn target_sql_dialect(profile: &ConnectionProfile) -> Option<&'static str> {
    let driver = profile.driver_name.to_ascii_lowercase();
    if profile.connection_type == crate::state::ConnectionType::Sqlite || driver.contains("sqlite")
    {
        Some("SQLite")
    } else if driver.contains("postgres") || driver.contains("psql") {
        Some("PostgreSQL")
    } else if driver.contains("mysql") || driver.contains("mariadb") {
        Some("MySQL")
    } else if driver.contains("snowflake") {
        Some("Snowflake")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::connection_target_label;
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};

    /// Builds a representative profile used by the shared query execution tests.
    fn profile_with_fields(
        connection_type: ConnectionType,
        fields: Vec<ConnectionFieldValue>,
    ) -> ConnectionProfile {
        ConnectionProfile {
            id: 1,
            name: String::from("Reporting"),
            description: None,
            connection_type,
            driver_name: match connection_type {
                ConnectionType::Odbc => String::from("SnowflakeDSIIDriver"),
                ConnectionType::Sqlite => String::from("SQLite"),
            },
            fields,
            allow_writes: false,
            supports_schemas: connection_type == ConnectionType::Odbc,
            schemas: Vec::new(),
            schemas_fetched: false,
        }
    }

    #[test]
    fn target_label_prefers_server_then_database_file_then_name() {
        let profile = profile_with_fields(
            ConnectionType::Odbc,
            vec![ConnectionFieldValue {
                key: String::from("server"),
                label: String::from("Server"),
                value: String::from("warehouse.example.com"),
                required: true,
                mask_in_ui: false,
                exclude_from_export: false,
            }],
        );

        assert_eq!(
            connection_target_label(&profile),
            "warehouse.example.com",
            "Connection target labels should prefer the configured server name when present."
        );
    }
}
