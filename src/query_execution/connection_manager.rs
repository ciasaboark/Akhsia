use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::state::{ConnectionProfile, ConnectionType};

use super::odbc;
use super::sqlite;
use super::{ExecutableQuery, ReportExecutionEvent, ReportExecutionUpdate};

const CONNECT_RETRY_LIMIT: u32 = 2;
const CONNECT_RETRY_BACKOFF: Duration = Duration::from_millis(150);
const DEFAULT_QUERY_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const RETIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// Owns long-lived runtime database workers for saved connection profiles.
#[derive(Clone, Debug, Default)]
pub(crate) struct ConnectionManager {
    /// Shared worker registry keyed by the stable connection profile id.
    inner: Arc<Mutex<ConnectionManagerInner>>,
}

/// Stores mutable connection manager state behind the public manager handle.
#[derive(Debug, Default)]
struct ConnectionManagerInner {
    /// Active runtime workers keyed by connection profile id.
    workers: HashMap<u64, ManagedConnectionWorker>,
    /// Removed connection ids that delayed UI work may still reference.
    removed_connection_ids: HashSet<u64>,
}

/// Stores the command sender and profile fingerprint for one worker thread.
#[derive(Debug)]
struct ManagedConnectionWorker {
    /// Monotonic worker generation used to reject stale messages after profile edits.
    generation: u64,
    /// Fingerprint of the saved profile used to create the worker.
    fingerprint: String,
    /// Shared retirement flag checked before queued work is executed.
    retired: Arc<AtomicBool>,
    /// Command channel used to enqueue connection work.
    sender: Sender<ConnectionCommand>,
}

/// Commands accepted by one stateful connection worker.
enum ConnectionCommand {
    /// Opens the backend connection without running report SQL.
    Connect(Sender<Result<(), String>>),
    /// Closes the backend connection without retiring the saved profile.
    Disconnect,
    /// Executes one report query, connecting first if needed.
    Execute(QueryWorkItem),
    /// Retires the connection and drains queued work.
    Retire,
}

/// One queued query execution request.
struct QueryWorkItem {
    /// Report id that should receive execution updates.
    report_id: u64,
    /// Report execution token used by the UI to discard stale updates.
    execution_token: u64,
    /// Connection name for the current batch queue.
    connection_name: String,
    /// Query index inside the report definition.
    query_index: usize,
    /// Absolute deadline measured from the original enqueue time.
    deadline: Instant,
    /// Query text and bind parameters to execute.
    query: ExecutableQuery,
    /// Channel receiving the per-report execution events.
    response_sender: Sender<ReportExecutionEvent>,
}

/// Runtime backend state owned by one worker thread.
enum StatefulBackend {
    /// SQLite backend with a reusable read-only connection.
    Sqlite {
        /// Live SQLite connection, opened on demand.
        connection: Option<rusqlite::Connection>,
    },
    /// ODBC backend with a reusable driver connection.
    Odbc {
        /// Live ODBC connection, opened on demand.
        connection: Option<odbc_api::Connection<'static>>,
    },
}

impl ConnectionManager {
    /// Enqueues a report query on the stateful worker for the supplied profile.
    pub(crate) fn enqueue_report_execution(
        &self,
        report_id: u64,
        execution_token: u64,
        connection_name: String,
        query_index: usize,
        connection_profile: ConnectionProfile,
        query: ExecutableQuery,
    ) -> Receiver<ReportExecutionEvent> {
        self.enqueue_report_execution_with_timeout(
            report_id,
            execution_token,
            connection_name,
            query_index,
            connection_profile,
            query,
            DEFAULT_QUERY_TIMEOUT,
        )
    }

    /// Enqueues a report query with a specific timeout; exposed for focused tests.
    pub(crate) fn enqueue_report_execution_with_timeout(
        &self,
        report_id: u64,
        execution_token: u64,
        connection_name: String,
        query_index: usize,
        connection_profile: ConnectionProfile,
        query: ExecutableQuery,
        timeout: Duration,
    ) -> Receiver<ReportExecutionEvent> {
        let (response_sender, response_receiver) = mpsc::channel();
        if self.is_removed(connection_profile.id) {
            let _ = response_sender.send(cancelled_event(
                report_id,
                execution_token,
                &connection_name,
                query_index,
            ));
            return response_receiver;
        }

        let deadline = Instant::now() + timeout;
        let command_sender = self.worker_sender_for_profile(connection_profile);
        let fallback_connection_name = connection_name.clone();
        let fallback_query_index = query_index;
        let work_item = QueryWorkItem {
            report_id,
            execution_token,
            connection_name,
            query_index,
            deadline,
            query,
            response_sender,
        };

        if command_sender
            .send(ConnectionCommand::Execute(work_item))
            .is_err()
        {
            // A dead worker is equivalent to a cancelled query from the report's perspective.
            let (fallback_sender, fallback_receiver) = mpsc::channel();
            let _ = fallback_sender.send(cancelled_event(
                report_id,
                execution_token,
                &fallback_connection_name,
                fallback_query_index,
            ));
            return fallback_receiver;
        }

        response_receiver
    }

    /// Requests that a connection worker establish its backend connection.
    pub(crate) fn connect(
        &self,
        connection_profile: ConnectionProfile,
    ) -> Receiver<Result<(), String>> {
        let (response_sender, response_receiver) = mpsc::channel();
        if self.is_removed(connection_profile.id) {
            let _ = response_sender.send(Err(String::from("Connection was removed.")));
            return response_receiver;
        }

        let command_sender = self.worker_sender_for_profile(connection_profile);
        if command_sender
            .send(ConnectionCommand::Connect(response_sender))
            .is_err()
        {
            let (fallback_sender, fallback_receiver) = mpsc::channel();
            let _ = fallback_sender.send(Err(String::from("Connection worker is not available.")));
            return fallback_receiver;
        }

        response_receiver
    }

    /// Requests that a connection worker close its backend connection.
    pub(crate) fn disconnect(&self, connection_id: u64) {
        let worker = self
            .inner
            .lock()
            .expect("connection manager mutex should not be poisoned")
            .workers
            .get(&connection_id)
            .map(|worker| worker.sender.clone());
        if let Some(worker) = worker {
            let _ = worker.send(ConnectionCommand::Disconnect);
        }
    }

    /// Immediately marks a connection runtime as retired and starts background cleanup.
    pub(crate) fn retire_connection(&self, connection_id: u64) {
        let mut inner = self
            .inner
            .lock()
            .expect("connection manager mutex should not be poisoned");
        inner.removed_connection_ids.insert(connection_id);
        let worker = inner.workers.remove(&connection_id);

        if let Some(worker) = worker {
            worker.retired.store(true, Ordering::SeqCst);
            let _ = worker.sender.send(ConnectionCommand::Retire);
        }
    }

    /// Removes workers for deleted profiles and refreshes edited profile workers.
    pub(crate) fn sync_profiles(&self, profiles: &[ConnectionProfile]) {
        let mut inner = self
            .inner
            .lock()
            .expect("connection manager mutex should not be poisoned");
        let fingerprints = profiles
            .iter()
            .map(|profile| (profile.id, profile_fingerprint(profile)))
            .collect::<HashMap<_, _>>();
        inner
            .removed_connection_ids
            .retain(|id| !fingerprints.contains_key(id));
        let retired_ids = inner
            .workers
            .iter()
            .filter_map(|(id, worker)| {
                let should_retire = fingerprints
                    .get(id)
                    .map(|fingerprint| fingerprint != &worker.fingerprint)
                    .unwrap_or(true);
                should_retire.then_some(*id)
            })
            .collect::<Vec<_>>();

        for id in retired_ids {
            if let Some(worker) = inner.workers.remove(&id) {
                worker.retired.store(true, Ordering::SeqCst);
                let _ = worker.sender.send(ConnectionCommand::Retire);
            }
        }
    }

    /// Returns the worker sender for a profile, creating a dead worker if necessary.
    fn worker_sender_for_profile(
        &self,
        connection_profile: ConnectionProfile,
    ) -> Sender<ConnectionCommand> {
        let mut inner = self
            .inner
            .lock()
            .expect("connection manager mutex should not be poisoned");
        let fingerprint = profile_fingerprint(&connection_profile);

        if let Some(worker) = inner.workers.get(&connection_profile.id)
            && worker.fingerprint == fingerprint
        {
            return worker.sender.clone();
        }

        if let Some(worker) = inner.workers.remove(&connection_profile.id) {
            worker.retired.store(true, Ordering::SeqCst);
            let _ = worker.sender.send(ConnectionCommand::Retire);
        }

        let generation = inner
            .workers
            .get(&connection_profile.id)
            .map(|worker| worker.generation + 1)
            .unwrap_or(1);
        let (sender, receiver) = mpsc::channel();
        let retired = Arc::new(AtomicBool::new(false));
        spawn_connection_worker(connection_profile.clone(), receiver, retired.clone());
        inner.workers.insert(
            connection_profile.id,
            ManagedConnectionWorker {
                generation,
                fingerprint,
                retired,
                sender: sender.clone(),
            },
        );
        sender
    }

    /// Returns whether the manager should reject delayed work for this connection id.
    fn is_removed(&self, connection_id: u64) -> bool {
        self.inner
            .lock()
            .expect("connection manager mutex should not be poisoned")
            .removed_connection_ids
            .contains(&connection_id)
    }
}

/// Starts one stateful worker thread for a saved connection profile.
fn spawn_connection_worker(
    connection_profile: ConnectionProfile,
    receiver: Receiver<ConnectionCommand>,
    retired: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        let mut backend = StatefulBackend::new(&connection_profile);
        let mut consecutive_connect_failures = 0u32;

        for command in receiver.iter() {
            match command {
                ConnectionCommand::Connect(response_sender) => {
                    let result = backend
                        .connect_with_retry(&connection_profile, &mut consecutive_connect_failures);
                    if result.is_ok() {
                        consecutive_connect_failures = 0;
                    }
                    let _ = response_sender.send(result);
                }
                ConnectionCommand::Disconnect => {
                    backend.disconnect();
                }
                ConnectionCommand::Execute(work_item) => {
                    if retired.load(Ordering::SeqCst) {
                        let _ = work_item.response_sender.send(cancelled_event(
                            work_item.report_id,
                            work_item.execution_token,
                            &work_item.connection_name,
                            work_item.query_index,
                        ));
                    } else {
                        backend.execute(
                            &connection_profile,
                            work_item,
                            &mut consecutive_connect_failures,
                        );
                    }
                }
                ConnectionCommand::Retire => {
                    drain_cancelled_work(&receiver);
                    backend.disconnect();
                    break;
                }
            }
        }
    });
}

impl StatefulBackend {
    /// Creates a disconnected backend matching the saved connection type.
    fn new(connection_profile: &ConnectionProfile) -> Self {
        match connection_profile.connection_type {
            ConnectionType::Sqlite => Self::Sqlite { connection: None },
            ConnectionType::Odbc => Self::Odbc { connection: None },
        }
    }

    /// Executes one queued query, connecting on demand before the statement runs.
    fn execute(
        &mut self,
        connection_profile: &ConnectionProfile,
        work_item: QueryWorkItem,
        consecutive_connect_failures: &mut u32,
    ) {
        if Instant::now() >= work_item.deadline {
            let _ = work_item.response_sender.send(timeout_event(
                work_item.report_id,
                work_item.execution_token,
                &work_item.connection_name,
                work_item.query_index,
                connection_profile,
            ));
            return;
        }

        let host = super::connection_target_label(connection_profile);
        let _ = work_item.response_sender.send(ReportExecutionEvent {
            report_id: work_item.report_id,
            execution_token: work_item.execution_token,
            connection_name: work_item.connection_name.clone(),
            query_index: work_item.query_index,
            update: ReportExecutionUpdate::Connecting { host: host.clone() },
        });

        let started_at = Instant::now();
        let connect_result =
            self.connect_with_retry(connection_profile, consecutive_connect_failures);
        if let Err(message) = connect_result {
            let _ = work_item.response_sender.send(ReportExecutionEvent {
                report_id: work_item.report_id,
                execution_token: work_item.execution_token,
                connection_name: work_item.connection_name.clone(),
                query_index: work_item.query_index,
                update: ReportExecutionUpdate::Failed { host, message },
            });
            return;
        }
        *consecutive_connect_failures = 0;

        if Instant::now() >= work_item.deadline {
            let _ = work_item.response_sender.send(timeout_event(
                work_item.report_id,
                work_item.execution_token,
                &work_item.connection_name,
                work_item.query_index,
                connection_profile,
            ));
            return;
        }

        let outcome = self.execute_connected(
            connection_profile,
            &work_item.query,
            &work_item.response_sender,
            work_item.report_id,
            work_item.execution_token,
            &work_item.connection_name,
            work_item.query_index,
        );
        let duration_ms = started_at.elapsed().as_millis() as u64;

        match outcome {
            Ok(row_count) => {
                let _ = work_item.response_sender.send(ReportExecutionEvent {
                    report_id: work_item.report_id,
                    execution_token: work_item.execution_token,
                    connection_name: work_item.connection_name.clone(),
                    query_index: work_item.query_index,
                    update: ReportExecutionUpdate::Succeeded {
                        host,
                        row_count,
                        duration_ms,
                    },
                });
            }
            Err(message) => {
                self.disconnect();
                let _ = work_item.response_sender.send(ReportExecutionEvent {
                    report_id: work_item.report_id,
                    execution_token: work_item.execution_token,
                    connection_name: work_item.connection_name.clone(),
                    query_index: work_item.query_index,
                    update: ReportExecutionUpdate::Failed { host, message },
                });
            }
        }
    }

    /// Connects the backend, retrying transient failures up to a bounded limit.
    fn connect_with_retry(
        &mut self,
        connection_profile: &ConnectionProfile,
        consecutive_connect_failures: &mut u32,
    ) -> Result<(), String> {
        if self.is_connected() {
            return Ok(());
        }

        loop {
            match self.connect_once(connection_profile) {
                Ok(()) => return Ok(()),
                Err(error) => {
                    *consecutive_connect_failures += 1;
                    if *consecutive_connect_failures > CONNECT_RETRY_LIMIT {
                        return Err(error);
                    }
                    thread::sleep(CONNECT_RETRY_BACKOFF);
                }
            }
        }
    }

    /// Returns whether this backend currently has a live database handle.
    fn is_connected(&self) -> bool {
        match self {
            StatefulBackend::Sqlite { connection } => connection.is_some(),
            StatefulBackend::Odbc { connection } => connection.is_some(),
        }
    }

    /// Attempts one backend-specific connection.
    fn connect_once(&mut self, connection_profile: &ConnectionProfile) -> Result<(), String> {
        match self {
            StatefulBackend::Sqlite { connection } => {
                *connection = Some(sqlite::connect(connection_profile)?);
                Ok(())
            }
            StatefulBackend::Odbc { connection } => {
                *connection = Some(odbc::connect(connection_profile)?);
                Ok(())
            }
        }
    }

    /// Executes a query using an already-connected backend handle.
    fn execute_connected(
        &mut self,
        connection_profile: &ConnectionProfile,
        query: &ExecutableQuery,
        sender: &Sender<ReportExecutionEvent>,
        report_id: u64,
        execution_token: u64,
        connection_name: &str,
        query_index: usize,
    ) -> Result<usize, String> {
        match self {
            StatefulBackend::Sqlite { connection } => sqlite::execute_query_on_connection(
                connection
                    .as_ref()
                    .ok_or_else(|| String::from("SQLite connection is not established."))?,
                query,
                sender,
                report_id,
                execution_token,
                connection_name,
                query_index,
            ),
            StatefulBackend::Odbc { connection } => odbc::execute_query_on_connection(
                connection
                    .as_ref()
                    .ok_or_else(|| String::from("ODBC connection is not established."))?,
                query,
                sender,
                report_id,
                execution_token,
                connection_name,
                query_index,
            ),
        }
        .map_err(|error| {
            let target = super::connection_target_label(connection_profile);
            format!("{error} ({target})")
        })
    }

    /// Drops any live backend handle so the next query reconnects.
    fn disconnect(&mut self) {
        match self {
            StatefulBackend::Sqlite { connection } => {
                *connection = None;
            }
            StatefulBackend::Odbc { connection } => {
                *connection = None;
            }
        }
    }
}

/// Cancels any work already queued when a worker is retiring.
fn drain_cancelled_work(receiver: &Receiver<ConnectionCommand>) {
    let retire_started = Instant::now();
    while retire_started.elapsed() <= RETIRE_TIMEOUT {
        match receiver.try_recv() {
            Ok(ConnectionCommand::Execute(work_item)) => {
                let _ = work_item.response_sender.send(cancelled_event(
                    work_item.report_id,
                    work_item.execution_token,
                    &work_item.connection_name,
                    work_item.query_index,
                ));
            }
            Ok(ConnectionCommand::Connect(response_sender)) => {
                let _ = response_sender.send(Err(String::from("Connection was cancelled.")));
            }
            Ok(ConnectionCommand::Disconnect) => {}
            Ok(ConnectionCommand::Retire) => {}
            Err(mpsc::TryRecvError::Empty) | Err(mpsc::TryRecvError::Disconnected) => break,
        }
    }
}

/// Builds the report-facing event used for query cancellation.
fn cancelled_event(
    report_id: u64,
    execution_token: u64,
    connection_name: &str,
    query_index: usize,
) -> ReportExecutionEvent {
    ReportExecutionEvent {
        report_id,
        execution_token,
        connection_name: connection_name.to_string(),
        query_index,
        update: ReportExecutionUpdate::QueryCancelled,
    }
}

/// Builds a timeout failure event for a query that exceeded its absolute deadline.
fn timeout_event(
    report_id: u64,
    execution_token: u64,
    connection_name: &str,
    query_index: usize,
    connection_profile: &ConnectionProfile,
) -> ReportExecutionEvent {
    ReportExecutionEvent {
        report_id,
        execution_token,
        connection_name: connection_name.to_string(),
        query_index,
        update: ReportExecutionUpdate::Failed {
            host: super::connection_target_label(connection_profile),
            message: String::from("Query timed out before it could complete."),
        },
    }
}

/// Creates a cheap fingerprint used to retire stale workers after profile edits.
fn profile_fingerprint(connection_profile: &ConnectionProfile) -> String {
    let mut fields = connection_profile
        .fields
        .iter()
        .map(|field| format!("{}={}", field.key, field.value))
        .collect::<Vec<_>>();
    fields.sort();
    format!(
        "{}|{}|{}|{}",
        connection_profile.name,
        connection_profile.driver_name,
        connection_profile.connection_type as u8,
        fields.join(";")
    )
}

#[cfg(test)]
mod tests {
    use super::{ConnectionManager, profile_fingerprint};
    use crate::query_execution::{ExecutableQuery, ReportExecutionUpdate};
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};
    use std::time::Duration;

    /// Creates a SQLite profile pointing at a non-existent file for manager tests.
    fn sqlite_profile(id: u64, database_file: &str) -> ConnectionProfile {
        ConnectionProfile {
            id,
            name: format!("SQLite {id}"),
            description: None,
            connection_type: ConnectionType::Sqlite,
            driver_name: String::from("SQLite"),
            fields: vec![ConnectionFieldValue {
                key: String::from("database_file"),
                label: String::from("Database File"),
                value: String::from(database_file),
                required: true,
                mask_in_ui: false,
                exclude_from_export: false,
            }],
            supports_schemas: false,
            schemas: Vec::new(),
            schemas_fetched: false,
        }
    }

    #[test]
    fn profile_fingerprint_changes_when_connection_fields_change() {
        /*
         * Edited connection profiles must retire their existing worker. If the
         * fingerprint misses a field value, the app could keep using a stale
         * database session after the user saves new settings.
         */
        let original = sqlite_profile(1, "/tmp/one.sqlite");
        let edited = sqlite_profile(1, "/tmp/two.sqlite");

        assert_ne!(
            profile_fingerprint(&original),
            profile_fingerprint(&edited),
            "Changing the database path should force a new runtime connection worker."
        );
    }

    #[test]
    fn queued_query_can_timeout_before_connection_work_starts() {
        /*
         * Query deadlines are measured from enqueue time, not from the moment a
         * worker starts executing them. A zero timeout should therefore fail
         * immediately without attempting to open the backend connection.
         */
        let manager = ConnectionManager::default();
        let receiver = manager.enqueue_report_execution_with_timeout(
            12,
            34,
            String::from("SQLite 1"),
            0,
            sqlite_profile(1, "/path/that/should/not/be/opened.sqlite"),
            ExecutableQuery {
                sql: String::from("select 1"),
                params: Vec::new(),
            },
            Duration::ZERO,
        );
        let event = receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("Timed out query should report a failure event promptly.");

        assert_eq!(event.report_id, 12);
        assert_eq!(event.execution_token, 34);
    }

    #[test]
    fn removed_connection_rejects_late_enqueued_queries_as_cancelled() {
        /*
         * The GTK refresh flow intentionally waits briefly before enqueueing
         * database work so the refresh overlay can paint. If the user deletes
         * the connection during that delay, the delayed closure may still hold
         * an old cloned profile. The manager must reject that stale profile
         * rather than silently recreating a worker for a removed connection.
         */
        let manager = ConnectionManager::default();
        let profile = sqlite_profile(7, "/path/that/should/not/be/opened.sqlite");
        manager.retire_connection(profile.id);

        let receiver = manager.enqueue_report_execution(
            12,
            34,
            String::from("SQLite 7"),
            0,
            profile,
            ExecutableQuery {
                sql: String::from("select 1"),
                params: Vec::new(),
            },
        );
        let event = receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("Removed connection should cancel stale queued work promptly.");

        assert!(
            matches!(event.update, ReportExecutionUpdate::QueryCancelled),
            "Removed connections should report query cancellation, not an execution failure."
        );
    }
}
