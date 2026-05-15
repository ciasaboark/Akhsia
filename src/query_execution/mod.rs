use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Instant;

use crate::state::{ConnectionProfile, ConnectionType, ResultColumn, ResultRow};

mod odbc;
pub(crate) mod sqlite;

/// Carries one worker-thread update for an in-flight report execution.
#[derive(Debug)]
pub(crate) struct ReportExecutionEvent {
    /// Stable report identifier receiving the execution update.
    pub(crate) report_id: u64,
    /// Execution token used to discard stale background results.
    pub(crate) execution_token: u64,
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
    },
}

/// Launches a blocking query execution on a worker thread and returns a receiver
/// that the GTK main loop can poll without freezing the UI.
pub(crate) fn spawn_report_execution(
    report_id: u64,
    execution_token: u64,
    connection_profile: ConnectionProfile,
    query_text: String,
) -> Receiver<ReportExecutionEvent> {
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        let host = connection_target_label(&connection_profile);
        let _ = sender.send(ReportExecutionEvent {
            report_id,
            execution_token,
            update: ReportExecutionUpdate::Connecting { host: host.clone() },
        });

        let started_at = Instant::now();
        let outcome = run_report_with_connection(
            &connection_profile,
            &query_text,
            &sender,
            report_id,
            execution_token,
        );
        let duration_ms = started_at.elapsed().as_millis() as u64;

        match outcome {
            Ok(row_count) => {
                let _ = sender.send(ReportExecutionEvent {
                    report_id,
                    execution_token,
                    update: ReportExecutionUpdate::Succeeded {
                        host,
                        row_count,
                        duration_ms,
                    },
                });
            }
            Err(message) => {
                let _ = sender.send(ReportExecutionEvent {
                    report_id,
                    execution_token,
                    update: ReportExecutionUpdate::Failed { host, message },
                });
            }
        }
    });

    receiver
}

/// Returns the user-facing host label shown in progress and error overlays.
pub(crate) fn connection_target_label(connection_profile: &ConnectionProfile) -> String {
    field_value(connection_profile, "server")
        .or_else(|| field_value(connection_profile, "database_file"))
        .unwrap_or_else(|| connection_profile.name.clone())
}

/// Dispatches query execution to the backend implied by the saved connection type.
fn run_report_with_connection(
    connection_profile: &ConnectionProfile,
    query_text: &str,
    sender: &mpsc::Sender<ReportExecutionEvent>,
    report_id: u64,
    execution_token: u64,
) -> Result<usize, String> {
    /*
     * The saved connection type is the single source of truth for the runtime
     * backend so UI labels and execution strategy cannot silently drift apart.
     */
    match connection_profile.connection_type {
        ConnectionType::Odbc => odbc::execute_query(
            connection_profile,
            query_text,
            sender,
            report_id,
            execution_token,
        ),
        ConnectionType::Sqlite => sqlite::execute_query(
            connection_profile,
            query_text,
            sender,
            report_id,
            execution_token,
        ),
    }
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
