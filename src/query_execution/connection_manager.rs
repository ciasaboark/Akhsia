use std::collections::{HashMap, HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::sql_completion::{SqlNamesFound, SqlNamesWanted};
use crate::state::{ConnectionProfile, ConnectionType};

use super::odbc;
use super::sqlite;
use super::{
    ApprovedQuery, QueryExecutionFailurePolicyV1, ReportExecutionEvent, ReportExecutionUpdate,
};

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
    /// When report ownership is managed, only these connection ids may open/reopen.
    report_connection_ids: Option<HashSet<u64>>,
    /// Active runtime workers keyed by connection profile id.
    workers: HashMap<u64, ManagedConnectionWorker>,
    /// Removed connection ids that delayed UI work may still reference.
    removed_connection_ids: HashSet<u64>,
    /// Connection-local batch queues keyed by connection profile id.
    batch_queues: HashMap<u64, Arc<Mutex<ConnectionQueryBatchQueueV1>>>,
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

/// Why names for the SQL editor were not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NamesError {
    /// There is no open connection, and one is never opened for this.
    NotConnected,
    /// They were not needed any more.
    Stopped,
    Failed(String),
}

/// Names to read through a connection, if it is open.
struct NamesRequest {
    wanted: SqlNamesWanted,
    /// Set when nobody waits for the names any more.
    stop: Arc<AtomicBool>,
    /// Dropped without a call when the connection is given up.
    respond: Box<dyn FnOnce(Result<SqlNamesFound, NamesError>) + Send>,
}

/// Commands accepted by one stateful connection worker.
enum ConnectionCommand {
    /// Opens the backend connection without running report SQL.
    Connect(Sender<Result<(), String>>),
    /// Closes the backend connection without retiring the saved profile.
    Disconnect,
    /// Executes one report query, connecting first if needed.
    Execute(QueryWorkItem),
    /// Reads names for the SQL editor, without ever connecting for that.
    ReadNames(NamesRequest),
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
    /// Sealed SQL and parameters authorized for this dispatch.
    query: ApprovedQuery,
    /// Channel receiving the per-report execution events.
    response_sender: Sender<ReportExecutionEvent>,
}

/// Represents one queued query inside a connection-local batch.
#[derive(Debug)]
pub(crate) struct ConnectionQueryWorkItemV1 {
    /// Report id that should receive execution updates.
    report_id: u64,
    /// Report execution token used by the UI to discard stale updates.
    execution_token: u64,
    /// Connection name for the current batch queue.
    connection_name: String,
    /// Query index inside the report definition.
    query_index: usize,
    /// Sealed SQL and parameters authorized for this dispatch.
    query: ApprovedQuery,
    /// Channel receiving the per-report execution events.
    response_sender: Sender<ReportExecutionEvent>,
}

/// Tracks whether a connection batch is open for queued work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectionBatchGateStateV1 {
    /// The queue is closed and must reconnect before work begins.
    Closed,
    /// The queue is opening its gate and waiting on the connection handshake.
    Opening,
    /// The gate is open and work can be dispatched.
    Open,
}

/// Stores the queued and active work for one connection batch.
#[derive(Debug)]
pub(crate) struct ConnectionQueryBatchQueueV1 {
    /// Queued work items waiting to become active.
    queued_queries: VecDeque<ConnectionQueryWorkItemV1>,
    /// Number of work items currently active for this connection.
    active_queries: usize,
    /// Maximum number of active queries allowed for this connection.
    max_concurrent_queries: usize,
    /// Current gate state for the connection batch.
    gate_state: ConnectionBatchGateStateV1,
}

impl ConnectionQueryBatchQueueV1 {
    /// Creates an empty batch queue with the supplied concurrency cap.
    fn new(max_concurrent_queries: usize) -> Self {
        Self {
            queued_queries: VecDeque::new(),
            active_queries: 0,
            max_concurrent_queries,
            gate_state: ConnectionBatchGateStateV1::Closed,
        }
    }

    /// Adds one work item to the tail of the connection-local queue.
    fn enqueue(&mut self, work_item: ConnectionQueryWorkItemV1) {
        self.queued_queries.push_back(work_item);
    }

    /// Marks the batch gate as opening before the connection handshake resolves.
    fn mark_opening(&mut self) {
        self.gate_state = ConnectionBatchGateStateV1::Opening;
    }

    /// Marks the batch gate as open so queued work can drain.
    fn mark_open(&mut self) {
        self.gate_state = ConnectionBatchGateStateV1::Open;
    }

    /// Returns whether the queue has no queued or active work left.
    fn is_drained(&self) -> bool {
        self.queued_queries.is_empty() && self.active_queries == 0
    }

    /// Pops one queued item when the gate is open and a slot is available.
    fn pop_ready_work_item(&mut self) -> Option<ConnectionQueryWorkItemV1> {
        if !matches!(self.gate_state, ConnectionBatchGateStateV1::Open) {
            return None;
        }
        if self.active_queries >= self.max_concurrent_queries {
            return None;
        }

        let work_item = self.queued_queries.pop_front()?;
        self.active_queries += 1;
        Some(work_item)
    }

    /// Marks one active work item as complete.
    fn finish_active_work_item(&mut self) {
        if self.active_queries > 0 {
            self.active_queries -= 1;
        }
    }

    /// Drains every queued item that can start right now.
    fn drain_ready_work_items(&mut self) -> Vec<ConnectionQueryWorkItemV1> {
        let mut work_items = Vec::new();
        while let Some(work_item) = self.pop_ready_work_item() {
            work_items.push(work_item);
        }
        work_items
    }
}

/// Runtime backend state owned by one worker thread.
enum StatefulBackend {
    /// SQLite backend with a reusable connection in the saved access mode.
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
    /// Consumes an approved query and enqueues it on the profile's stateful worker.
    pub(crate) fn enqueue_report_execution(
        &self,
        report_id: u64,
        execution_token: u64,
        connection_name: String,
        query_index: usize,
        connection_profile: ConnectionProfile,
        query: ApprovedQuery,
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

    /// Consumes an approved query with a specific timeout; there is no raw-SQL overload.
    pub(crate) fn enqueue_report_execution_with_timeout(
        &self,
        report_id: u64,
        execution_token: u64,
        connection_name: String,
        query_index: usize,
        connection_profile: ConnectionProfile,
        query: ApprovedQuery,
        timeout: Duration,
    ) -> Receiver<ReportExecutionEvent> {
        let (response_sender, response_receiver) = mpsc::channel();
        if query.is_cancelled() || self.is_removed(connection_profile.id) {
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

    /// Enqueues a connection-local batch whose work items already contain approved queries.
    pub(crate) fn enqueue_report_execution_batch(
        &self,
        report_id: u64,
        execution_token: u64,
        connection_profile: ConnectionProfile,
        work_items: Vec<ConnectionQueryWorkItemV1>,
    ) -> Receiver<ReportExecutionEvent> {
        let (response_sender, response_receiver) = mpsc::channel();
        if self.is_removed(connection_profile.id) {
            for work_item in work_items {
                let _ = response_sender.send(cancelled_event(
                    work_item.report_id,
                    work_item.execution_token,
                    &work_item.connection_name,
                    work_item.query_index,
                ));
            }
            return response_receiver;
        }

        let batch_queue = self.batch_queue_for_profile(connection_profile.id);
        let should_open_gate = {
            let mut queue = batch_queue
                .lock()
                .expect("connection batch queue mutex should not be poisoned");
            for mut work_item in work_items {
                work_item.response_sender = response_sender.clone();
                if cancel_batch_work_if_requested(&work_item) { continue; }
                queue.enqueue(work_item);
            }
            if queue.is_drained() { return response_receiver; }
            match queue.gate_state {
                ConnectionBatchGateStateV1::Closed => {
                    queue.mark_opening();
                    true
                }
                ConnectionBatchGateStateV1::Opening => false,
                ConnectionBatchGateStateV1::Open => false,
            }
        };

        if should_open_gate {
            let connection_manager = self.clone();
            let batch_queue = batch_queue.clone();
            let connection_profile_for_gate = connection_profile.clone();
            let connect_receiver = self.connect(connection_profile.clone());
            thread::spawn(move || {
                let gate_result = connect_receiver.recv();
                match gate_result {
                    Ok(Ok(())) => {
                        {
                            let mut queue = batch_queue
                                .lock()
                                .expect("connection batch queue mutex should not be poisoned");
                            queue.mark_open();
                        }
                        connection_manager
                            .pump_connection_batch_queue(connection_profile_for_gate, batch_queue);
                    }
                    Ok(Err(message)) => {
                        connection_manager.fail_connection_batch_queue(
                            connection_profile_for_gate,
                            batch_queue,
                            message,
                        );
                    }
                    Err(_) => {
                        crate::crash_reporting::report("connection.worker_stopped", "batch_gate");
                        connection_manager.fail_connection_batch_queue(
                            connection_profile_for_gate,
                            batch_queue,
                            String::from(
                                "Connection worker stopped before opening the batch gate.",
                            ),
                        );
                    }
                }
            });
        } else {
            self.pump_connection_batch_queue(connection_profile, batch_queue);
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
            let _ = response_sender.send(Err(String::from("Connection is unavailable or no longer used by an open report.")));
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

    /// Reads names through the open connection of a profile. This never opens one, as that could ask the user to sign in.
    pub(crate) fn read_names(
        &self,
        connection_id: u64,
        wanted: SqlNamesWanted,
        stop: Arc<AtomicBool>,
        respond: impl FnOnce(Result<SqlNamesFound, NamesError>) + Send + 'static,
    ) {
        let worker = self
            .inner
            .lock()
            .expect("connection manager mutex should not be poisoned")
            .workers
            .get(&connection_id)
            .map(|worker| worker.sender.clone());
        match worker {
            Some(worker) => {
                let _ = worker.send(ConnectionCommand::ReadNames(NamesRequest { wanted, stop, respond: Box::new(respond) }));
            }
            None => respond(Err(NamesError::NotConnected)),
        }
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
        inner.batch_queues.remove(&connection_id);

        if let Some(worker) = worker {
            worker.retired.store(true, Ordering::SeqCst);
            let _ = worker.sender.send(ConnectionCommand::Retire);
        }
    }

    /// Retains sessions only for connections referenced by open reports. Unlike
    /// deletion, release does not remove the saved profile: a later report can
    /// reauthorize it. The allow-list also rejects stale delayed connect requests.
    pub(crate) fn retain_report_connections(&self, connection_ids: &HashSet<u64>) {
        let mut inner = self.inner.lock().expect("connection manager mutex should not be poisoned");
        inner.report_connection_ids = Some(connection_ids.clone());
        let unused: Vec<_> = inner.workers.keys().copied()
            .filter(|id| !connection_ids.contains(id)).collect();
        for id in unused {
            if let Some(worker) = inner.workers.remove(&id) {
                worker.retired.store(true, Ordering::SeqCst);
                let _ = worker.sender.send(ConnectionCommand::Retire);
            }
        }
        inner.batch_queues.retain(|id, _| connection_ids.contains(id));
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
            inner.batch_queues.remove(&id);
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

        // Recheck under the creation lock: ownership can change between the
        // public enqueue/connect check and this worker creation boundary.
        if inner.removed_connection_ids.contains(&connection_profile.id)
            || inner.report_connection_ids.as_ref().is_some_and(|ids| !ids.contains(&connection_profile.id)) {
            let (sender, receiver) = mpsc::channel();
            drop(receiver);
            return sender;
        }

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
        let _ = spawn_connection_worker(connection_profile.clone(), receiver, retired.clone());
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
        let inner = self.inner
            .lock()
            .expect("connection manager mutex should not be poisoned");
        inner.removed_connection_ids.contains(&connection_id)
            || inner.report_connection_ids.as_ref().is_some_and(|ids| !ids.contains(&connection_id))
    }

    /// Returns the shared batch queue for one connection profile id.
    fn batch_queue_for_profile(
        &self,
        connection_id: u64,
    ) -> Arc<Mutex<ConnectionQueryBatchQueueV1>> {
        let mut inner = self
            .inner
            .lock()
            .expect("connection manager mutex should not be poisoned");
        inner
            .batch_queues
            .entry(connection_id)
            .or_insert_with(|| {
                Arc::new(Mutex::new(ConnectionQueryBatchQueueV1::new(
                    super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
                )))
            })
            .clone()
    }

    /// Drains the next ready work items for one open connection batch.
    fn pump_connection_batch_queue(
        &self,
        connection_profile: ConnectionProfile,
        batch_queue: Arc<Mutex<ConnectionQueryBatchQueueV1>>,
    ) {
        let (ready_work_items, is_drained) = {
            let mut queue = batch_queue
                .lock()
                .expect("connection batch queue mutex should not be poisoned");
            let ready_work_items = queue.drain_ready_work_items();
            let is_drained = queue.is_drained();
            (ready_work_items, is_drained)
        };

        if ready_work_items.is_empty() {
            if is_drained {
                self.remove_batch_queue(connection_profile.id);
            }
            return;
        }

        for work_item in ready_work_items {
            self.spawn_connection_batch_query_worker(
                connection_profile.clone(),
                batch_queue.clone(),
                work_item,
            );
        }
    }

    /// Runs one batch query on a background thread.
    fn spawn_connection_batch_query_worker(
        &self,
        connection_profile: ConnectionProfile,
        batch_queue: Arc<Mutex<ConnectionQueryBatchQueueV1>>,
        work_item: ConnectionQueryWorkItemV1,
    ) {
        let connection_manager = self.clone();
        thread::spawn(move || {
            connection_manager.execute_connection_batch_work_item(&connection_profile, &work_item);
            connection_manager.finish_connection_batch_work_item(connection_profile, batch_queue);
        });
    }

    /// Executes one queued batch work item and emits the matching report events.
    fn execute_connection_batch_work_item(
        &self,
        connection_profile: &ConnectionProfile,
        work_item: &ConnectionQueryWorkItemV1,
    ) {
        if self.is_removed(connection_profile.id) { work_item.query.cancellation_handle().cancel(); }
        if cancel_batch_work_if_requested(work_item) { return; }
        let host = super::connection_target_label(connection_profile);
        let _ = work_item.response_sender.send(ReportExecutionEvent {
            report_id: work_item.report_id,
            execution_token: work_item.execution_token,
            connection_name: work_item.connection_name.clone(),
            query_index: work_item.query_index,
            update: ReportExecutionUpdate::Connecting { host: host.clone() },
        });

        match connection_profile.connection_type {
            ConnectionType::Sqlite => match sqlite::connect_classified(connection_profile) {
                Ok(connection) => {
                    if self.is_removed(connection_profile.id) { work_item.query.cancellation_handle().cancel(); }
                    if cancel_batch_work_if_requested(work_item) { return; }
                    let result = sqlite::execute_query_on_connection(
                        &connection,
                        &work_item.query,
                        &work_item.response_sender,
                        work_item.report_id,
                        work_item.execution_token,
                        &work_item.connection_name,
                        work_item.query_index,
                    );
                    if cancel_batch_work_if_requested(work_item) { return; }
                    if let Err(message) = result {
                        self.send_batch_failure_event(
                            work_item,
                            host,
                            message,
                            sqlite::sqlite_failure_policy(),
                            None,
                        );
                    }
                }
                Err(failure) => {
                    self.send_batch_failure_event(
                        work_item,
                        host,
                        failure.message,
                        sqlite::sqlite_failure_policy(),
                        failure.kind,
                    );
                }
            },
            ConnectionType::Odbc => match odbc::connect_classified(connection_profile) {
                Ok(connection) => {
                    if self.is_removed(connection_profile.id) { work_item.query.cancellation_handle().cancel(); }
                    if cancel_batch_work_if_requested(work_item) { return; }
                    let result = odbc::execute_query_on_connection(
                        &connection,
                        &work_item.query,
                        &work_item.response_sender,
                        work_item.report_id,
                        work_item.execution_token,
                        &work_item.connection_name,
                        work_item.query_index,
                    );
                    if cancel_batch_work_if_requested(work_item) { return; }
                    if let Err(error) = result {
                        self.send_batch_failure_event(
                            work_item,
                            host,
                            error.message,
                            error.failure_policy,
                            error.kind,
                        );
                    }
                }
                Err(failure) => {
                    self.send_batch_failure_event(
                        work_item,
                        host,
                        failure.message,
                        QueryExecutionFailurePolicyV1::FailBatch,
                        failure.kind,
                    );
                }
            },
        }
    }

    /// Emits a batch failure event for one work item.
    fn send_batch_failure_event(
        &self,
        work_item: &ConnectionQueryWorkItemV1,
        host: String,
        message: String,
        failure_policy: QueryExecutionFailurePolicyV1,
        kind: Option<crate::state::FailureKind>,
    ) {
        if cancel_batch_work_if_requested(work_item) { return; }
        let _ = work_item.response_sender.send(ReportExecutionEvent {
            report_id: work_item.report_id,
            execution_token: work_item.execution_token,
            connection_name: work_item.connection_name.clone(),
            query_index: work_item.query_index,
            update: ReportExecutionUpdate::Failed {
                host,
                message,
                failure_policy,
                kind,
            },
        });
    }

    /// Marks one batch work item finished and drains the next queued items.
    fn finish_connection_batch_work_item(
        &self,
        connection_profile: ConnectionProfile,
        batch_queue: Arc<Mutex<ConnectionQueryBatchQueueV1>>,
    ) {
        {
            let mut queue = batch_queue
                .lock()
                .expect("connection batch queue mutex should not be poisoned");
            queue.finish_active_work_item();
        }
        self.pump_connection_batch_queue(connection_profile, batch_queue);
    }

    /// Fails every queued item in one batch when the gate never opens.
    fn fail_connection_batch_queue(
        &self,
        connection_profile: ConnectionProfile,
        batch_queue: Arc<Mutex<ConnectionQueryBatchQueueV1>>,
        message: String,
    ) {
        let queued_work_items = {
            let mut queue = batch_queue
                .lock()
                .expect("connection batch queue mutex should not be poisoned");
            queue.gate_state = ConnectionBatchGateStateV1::Closed;
            queue.active_queries = 0;
            queue.queued_queries.drain(..).collect::<Vec<_>>()
        };

        let host = super::connection_target_label(&connection_profile);
        for work_item in queued_work_items {
            if cancel_batch_work_if_requested(&work_item) { continue; }
            let _ = work_item.response_sender.send(ReportExecutionEvent {
                report_id: work_item.report_id,
                execution_token: work_item.execution_token,
                connection_name: work_item.connection_name.clone(),
                query_index: work_item.query_index,
                update: ReportExecutionUpdate::Failed {
                    host: host.clone(),
                    message: message.clone(),
                    failure_policy: QueryExecutionFailurePolicyV1::FailBatch,
                    kind: None,
                },
            });
        }
        self.remove_batch_queue(connection_profile.id);
    }

    /// Removes a batch queue after it has drained or failed.
    fn remove_batch_queue(&self, connection_id: u64) {
        let mut inner = self
            .inner
            .lock()
            .expect("connection manager mutex should not be poisoned");
        inner.batch_queues.remove(&connection_id);
    }
}

/// Starts one stateful worker thread for a saved connection profile.
fn spawn_connection_worker(
    connection_profile: ConnectionProfile,
    receiver: Receiver<ConnectionCommand>,
    retired: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut backend = StatefulBackend::new(&connection_profile);
        let mut consecutive_connect_failures = 0u32;

        for command in receiver.iter() {
            match command {
                ConnectionCommand::Connect(response_sender) => {
                    if retired.load(Ordering::SeqCst) {
                        let _ = response_sender.send(Err(String::from("Connection is no longer in use.")));
                        continue;
                    }
                    let result = backend
                        .connect_with_retry(&connection_profile, &mut consecutive_connect_failures);
                    if retired.load(Ordering::SeqCst) {
                        backend.disconnect();
                        let _ = response_sender.send(Err(String::from("Connection is no longer in use.")));
                        continue;
                    }
                    if result.is_ok() {
                        consecutive_connect_failures = 0;
                    }
                    let _ = response_sender.send(result.map_err(|failure| failure.message));
                }
                ConnectionCommand::Disconnect => {
                    backend.disconnect();
                }
                ConnectionCommand::Execute(work_item) => {
                    if retired.load(Ordering::SeqCst) || work_item.query.is_cancelled() {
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
                            &retired,
                        );
                    }
                }
                ConnectionCommand::ReadNames(request) => {
                    let result = if retired.load(Ordering::SeqCst) || request.stop.load(Ordering::Relaxed) {
                        Err(NamesError::Stopped)
                    } else {
                        backend.read_names(&request.wanted, &request.stop)
                    };
                    (request.respond)(result);
                }
                ConnectionCommand::Retire => {
                    drain_cancelled_work(&receiver);
                    backend.disconnect();
                    break;
                }
            }
        }
    })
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
        retired: &AtomicBool,
    ) {
        if retired.load(Ordering::SeqCst) { work_item.query.cancellation_handle().cancel(); }
        if cancel_work_if_requested(&work_item) { return; }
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
        if retired.load(Ordering::SeqCst) { work_item.query.cancellation_handle().cancel(); }
        // Opening/retrying a connection may block. Cancellation during that
        // interval must be observed before preparing or executing any SQL.
        if cancel_work_if_requested(&work_item) { return; }
        if let Err(failure) = connect_result {
            let _ = work_item.response_sender.send(ReportExecutionEvent {
                report_id: work_item.report_id,
                execution_token: work_item.execution_token,
                connection_name: work_item.connection_name.clone(),
                query_index: work_item.query_index,
                update: ReportExecutionUpdate::Failed {
                    host,
                    message: failure.message,
                    failure_policy: QueryExecutionFailurePolicyV1::FailBatch,
                    kind: failure.kind,
                },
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
        if cancel_work_if_requested(&work_item) { return; }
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
                    update: ReportExecutionUpdate::Failed {
                        host,
                        message,
                        failure_policy: QueryExecutionFailurePolicyV1::FailBatch,
                        kind: None,
                    },
                });
            }
        }
    }

    /// Connects the backend, retrying transient failures up to a bounded limit.
    fn connect_with_retry(
        &mut self,
        connection_profile: &ConnectionProfile,
        consecutive_connect_failures: &mut u32,
    ) -> Result<(), super::ConnectFailure> {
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

    /// Reads names through the connection if it is open. One that turns out to be broken is closed.
    fn read_names(&mut self, wanted: &SqlNamesWanted, stop: &AtomicBool) -> Result<SqlNamesFound, NamesError> {
        // The names of SQLite databases are read from their files.
        let StatefulBackend::Odbc { connection } = self else { return Err(NamesError::NotConnected) };
        let open = connection.as_ref().ok_or(NamesError::NotConnected)?;
        // The ODBC library panics when it cannot clean up, which must not end the thread that reports use as well.
        let result = catch_unwind(AssertUnwindSafe(|| super::odbc_structure::names(open, wanted, stop)));
        let message = match result {
            Ok(Ok(found)) => return Ok(found),
            Ok(Err(_)) if stop.load(Ordering::Relaxed) => return Err(NamesError::Stopped),
            Ok(Err(message)) if !open.is_dead().unwrap_or(false) => message,
            _ => {
                log::info!("The connection was lost while names were read from it");
                let lost = connection.take();
                let _ = catch_unwind(AssertUnwindSafe(|| drop(lost)));
                return Err(NamesError::NotConnected);
            }
        };
        Err(NamesError::Failed(message))
    }

    /// Returns whether this backend currently has a live database handle.
    fn is_connected(&self) -> bool {
        match self {
            StatefulBackend::Sqlite { connection } => connection.is_some(),
            StatefulBackend::Odbc { connection } => connection.is_some(),
        }
    }

    /// Attempts one backend-specific connection.
    fn connect_once(&mut self, connection_profile: &ConnectionProfile) -> Result<(), super::ConnectFailure> {
        match self {
            StatefulBackend::Sqlite { connection } => {
                *connection = Some(sqlite::connect_classified(connection_profile)?);
                Ok(())
            }
            StatefulBackend::Odbc { connection } => {
                *connection = Some(odbc::connect_classified(connection_profile)?);
                Ok(())
            }
        }
    }

    /// Executes a query using an already-connected backend handle.
    fn execute_connected(
        &mut self,
        connection_profile: &ConnectionProfile,
        query: &ApprovedQuery,
        sender: &Sender<ReportExecutionEvent>,
        report_id: u64,
        execution_token: u64,
        connection_name: &str,
        query_index: usize,
    ) -> Result<usize, String> {
        let target = super::connection_target_label(connection_profile);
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
            )
            .map_err(|error| format!("{error} ({target})")),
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
            )
            .map_err(|error| format!("{} ({target})", error.message)),
        }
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
            Ok(ConnectionCommand::Disconnect | ConnectionCommand::ReadNames(_)) => {}
            Ok(ConnectionCommand::Retire) => {}
            Err(mpsc::TryRecvError::Empty) | Err(mpsc::TryRecvError::Disconnected) => break,
        }
    }
}

/// Emits cancellation for a revoked stateful request without touching its database.
fn cancel_work_if_requested(work_item: &QueryWorkItem) -> bool {
    if !work_item.query.is_cancelled() { return false; }
    let _ = work_item.response_sender.send(cancelled_event(
        work_item.report_id, work_item.execution_token, &work_item.connection_name, work_item.query_index,
    ));
    true
}

/// Emits cancellation for a revoked connection-local batch request.
fn cancel_batch_work_if_requested(work_item: &ConnectionQueryWorkItemV1) -> bool {
    if !work_item.query.is_cancelled() { return false; }
    let _ = work_item.response_sender.send(cancelled_event(
        work_item.report_id, work_item.execution_token, &work_item.connection_name, work_item.query_index,
    ));
    true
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
            failure_policy: QueryExecutionFailurePolicyV1::FailBatch,
            kind: None,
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
        "{}|{}|{}|{}|{}",
        connection_profile.name,
        connection_profile.driver_name,
        connection_profile.connection_type as u8,
        connection_profile.allow_writes,
        fields.join(";")
    )
}

#[cfg(test)]
mod tests {
    /// Releasing the last report must really close SQLite, reject stale opens and allow later reuse.
    #[test]
    fn reading_names_never_opens_a_connection() {
        let wanted = super::SqlNamesWanted::Overview;
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut closed = super::StatefulBackend::Odbc { connection: None };
        assert_eq!(closed.read_names(&wanted, &stop), Err(super::NamesError::NotConnected));
        assert!(!closed.is_connected());

        let manager = super::ConnectionManager::default();
        let (sender, receiver) = std::sync::mpsc::channel();
        manager.read_names(1, wanted, stop, move |result| sender.send(result).unwrap());
        assert_eq!(receiver.recv().unwrap(), Err(super::NamesError::NotConnected));
        assert!(manager.inner.lock().unwrap().workers.is_empty());
    }

    #[test]
    fn report_connection_retention_closes_unused_sessions_and_prevents_reopening() {
        let path = std::env::temp_dir().join(format!("akhsia-report-owned-{}.sqlite", uuid::Uuid::new_v4()));
        let observer = rusqlite::Connection::open(&path).unwrap();
        observer.busy_timeout(Duration::from_secs(2)).unwrap();
        let mut profile = sqlite_profile(94, path.to_str().unwrap());
        profile.allow_writes = true;
        let mut other = sqlite_profile(95, ":memory:");
        other.allow_writes = true;
        let manager = ConnectionManager::default();
        let used = std::collections::HashSet::from([profile.id, other.id]);
        manager.retain_report_connections(&used);
        manager.connect(profile.clone()).recv_timeout(Duration::from_secs(2)).unwrap().unwrap();
        manager.connect(other.clone()).recv_timeout(Duration::from_secs(2)).unwrap().unwrap();
        let retired = manager.inner.lock().unwrap().workers[&profile.id].retired.clone();
        let other_retired = manager.inner.lock().unwrap().workers[&other.id].retired.clone();

        /*
         * Hold an exclusive transaction in the real managed connection. Merely
         * deleting UI state or a registry entry would not release this lock.
         * The observer can acquire its own lock only after the backend closes.
         */
        let events = manager.enqueue_report_execution(1, 1, profile.name.clone(), 0, profile.clone(),
            super::ApprovedQuery::for_test(ExecutableQuery { sql: String::from("BEGIN EXCLUSIVE"), params: Vec::new() }));
        loop {
            match events.recv_timeout(Duration::from_secs(2)).unwrap().update {
                ReportExecutionUpdate::Succeeded { .. } => break,
                ReportExecutionUpdate::Failed { message, .. } => panic!("Lock setup failed: {message}"),
                _ => {}
            }
        }
        manager.retain_report_connections(&used);
        assert!(!retired.load(std::sync::atomic::Ordering::SeqCst),
            "Another open report sharing this connection must keep its session.");
        manager.retain_report_connections(&std::collections::HashSet::from([other.id]));
        assert!(retired.load(std::sync::atomic::Ordering::SeqCst));
        assert!(!other_retired.load(std::sync::atomic::Ordering::SeqCst),
            "Closing one report must preserve another report's database session.");
        assert_eq!(manager.inner.lock().unwrap().workers.len(), 1);
        observer.execute_batch("BEGIN EXCLUSIVE; ROLLBACK").expect("The unused backend must close and release its database lock.");

        // A timer or late connect request cannot undo last-report cleanup.
        assert!(manager.connect(profile.clone()).recv_timeout(Duration::from_secs(2)).unwrap().is_err());
        let events = manager.enqueue_report_execution(1, 1, profile.name.clone(), 0, profile.clone(),
            super::ApprovedQuery::read_only(ExecutableQuery { sql: String::from("SELECT 1"), params: Vec::new() }, "Generic SQL").unwrap());
        assert!(matches!(events.recv_timeout(Duration::from_secs(2)).unwrap().update, ReportExecutionUpdate::QueryCancelled));
        assert_eq!(manager.inner.lock().unwrap().workers.len(), 1);

        // A later report may use the saved profile again; release is not deletion.
        manager.retain_report_connections(&used);
        manager.connect(profile.clone()).recv_timeout(Duration::from_secs(2)).unwrap().unwrap();
        manager.retain_report_connections(&std::collections::HashSet::new());
        assert!(manager.inner.lock().unwrap().workers.is_empty());
        assert!(other_retired.load(std::sync::atomic::Ordering::SeqCst),
            "With no owners left, every database session must be released.");
        drop(observer);
        std::fs::remove_file(path).unwrap();
    }
    /// Revocation before a delayed enqueue must cancel without even opening a database.
    #[test]
    fn revoked_query_is_rejected_before_manager_dispatch() {
        let manager = ConnectionManager::default();
        let profile = sqlite_profile(91, "/must/not/open/revoked.sqlite");
        let query = super::ApprovedQuery::for_test(ExecutableQuery {
            sql: String::from("INSERT INTO entries VALUES(1)"), params: Vec::new(),
        });
        let cancellation = query.cancellation_handle();
        cancellation.cancel();
        let events = manager.enqueue_report_execution(1, 1, profile.name.clone(), 0, profile.clone(), query);
        assert!(matches!(events.recv_timeout(Duration::from_secs(2)).unwrap().update,
            ReportExecutionUpdate::QueryCancelled));
        assert!(!manager.inner.lock().unwrap().workers.contains_key(&profile.id),
            "A revoked dispatch must not create a worker or attempt a connection.");
    }

    /// Cancellation must still prevent a write after the request has entered a worker queue.
    #[test]
    fn revoked_queued_write_is_skipped_and_unrelated_work_runs() {
        let path = std::env::temp_dir().join(format!("akhsia-revoked-{}.sqlite", uuid::Uuid::new_v4()));
        let database = rusqlite::Connection::open(&path).unwrap();
        database.execute_batch("CREATE TABLE entries(value INTEGER)").unwrap();
        let mut profile = sqlite_profile(92, path.to_str().unwrap());
        profile.allow_writes = true;
        let (commands, receiver) = mpsc::channel();
        let (events, results) = mpsc::channel();
        let revoked = super::ApprovedQuery::for_test(ExecutableQuery {
            sql: String::from("INSERT INTO entries VALUES(1)"), params: Vec::new(),
        });
        let cancellation = revoked.cancellation_handle();
        commands.send(super::ConnectionCommand::Execute(super::QueryWorkItem {
            report_id: 1, execution_token: 1, connection_name: profile.name.clone(), query_index: 0,
            deadline: std::time::Instant::now() + Duration::from_secs(5), query: revoked,
            response_sender: events.clone(),
        })).unwrap();

        /*
         * Cancel AFTER enqueueing, then start the real worker. This deterministic
         * ordering exercises its independent cancellation check without timing
         * sleeps or a fake database. A different report's approved insert must
         * still succeed on the same connection, proving cancellation is scoped.
         */
        cancellation.cancel();
        commands.send(super::ConnectionCommand::Execute(super::QueryWorkItem {
            report_id: 2, execution_token: 2, connection_name: profile.name.clone(), query_index: 0,
            deadline: std::time::Instant::now() + Duration::from_secs(5),
            query: super::ApprovedQuery::for_test(ExecutableQuery {
                sql: String::from("INSERT INTO entries VALUES(2)"), params: Vec::new(),
            }), response_sender: events,
        })).unwrap();
        let worker = super::spawn_connection_worker(profile, receiver,
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)));
        let mut cancelled = false;
        loop {
            let event = results.recv_timeout(Duration::from_secs(5)).unwrap();
            match event.update {
                ReportExecutionUpdate::QueryCancelled => {
                    assert_eq!(event.report_id, 1);
                    cancelled = true;
                }
                ReportExecutionUpdate::Succeeded { .. } => {
                    assert_eq!(event.report_id, 2);
                    break;
                }
                ReportExecutionUpdate::Failed { message, .. } => panic!("Unexpected failure: {message}"),
                _ => {}
            }
        }
        assert!(cancelled);
        commands.send(super::ConnectionCommand::Retire).unwrap();
        worker.join().unwrap();
        let values: Vec<i64> = database.prepare("SELECT value FROM entries").unwrap()
            .query_map([], |row| row.get(0)).unwrap().collect::<Result<_, _>>().unwrap();
        assert_eq!(values, vec![2], "The revoked INSERT must never modify the database.");
        drop(database);
        std::fs::remove_file(path).unwrap();
    }

    /// The separate batch enqueue/worker path must enforce revocation as well.
    #[test]
    fn revoked_batch_requests_are_cancelled_without_connecting() {
        let manager = ConnectionManager::default();
        let profile = sqlite_profile(93, "/must/not/open/revoked-batch.sqlite");
        let item = batch_work_item(0, &profile.name);
        item.query.cancellation_handle().cancel();
        let events = manager.enqueue_report_execution_batch(1, 1, profile.clone(), vec![item]);
        assert!(matches!(events.recv_timeout(Duration::from_secs(2)).unwrap().update,
            ReportExecutionUpdate::QueryCancelled));
        assert!(manager.inner.lock().unwrap().workers.is_empty());

        // Bypass the enqueue check deliberately to prove the batch worker also
        // rejects a request revoked while waiting for a connection/queue slot.
        let mut item = batch_work_item(1, &profile.name);
        let (sender, events) = mpsc::channel();
        item.response_sender = sender;
        item.query.cancellation_handle().cancel();
        manager.execute_connection_batch_work_item(&profile, &item);
        assert!(matches!(events.recv_timeout(Duration::from_secs(2)).unwrap().update,
            ReportExecutionUpdate::QueryCancelled));
    }

    /// A permission edit must retire the old worker rather than reuse a session with stale
    /// capabilities. This applies in both directions, especially revoking write permission.
    #[test]
    fn access_mode_changes_retire_existing_connection_workers() {
        let manager = ConnectionManager::default();
        let path = std::env::temp_dir().join(format!(
            "akhsia-access-reconnect-{}.sqlite", uuid::Uuid::new_v4()
        ));
        let setup = rusqlite::Connection::open(&path).unwrap();
        setup.execute_batch("CREATE TABLE entries(value INTEGER)").unwrap();
        drop(setup);
        let mut profile = sqlite_profile(88, path.to_str().unwrap());

        /*
         * Use a real open session rather than a failed connection attempt. The
         * fingerprint alone cannot prove that the replacement session actually
         * enforces its new permissions. Test revocation after granting access,
         * since accidentally reusing the writable session is the critical case.
         */
        for allow_writes in [false, true, false] {
            if profile.allow_writes != allow_writes {
                let original_fingerprint = profile_fingerprint(&profile);
                let retired = manager.inner.lock().unwrap().workers[&profile.id].retired.clone();
                profile.allow_writes = allow_writes;
                assert_ne!(original_fingerprint, profile_fingerprint(&profile));
                manager.sync_profiles(&[profile.clone()]);
                assert!(retired.load(std::sync::atomic::Ordering::SeqCst));
                assert!(!manager.inner.lock().unwrap().workers.contains_key(&profile.id));
            }
            manager.connect(profile.clone())
                .recv_timeout(Duration::from_secs(2)).unwrap().unwrap();
            assert_eq!(
                manager.inner.lock().unwrap().workers[&profile.id].fingerprint,
                profile_fingerprint(&profile)
            );

            let receiver = manager.enqueue_report_execution(
                1, 1, profile.name.clone(), 0, profile.clone(), super::ApprovedQuery::for_test(ExecutableQuery {
                    sql: String::from("INSERT INTO entries VALUES(1)"),
                    params: Vec::new(),
                }),
            );
            loop {
                let event = receiver.recv_timeout(Duration::from_secs(2))
                    .expect("The replacement session should finish the permission probe promptly.");
                match event.update {
                    ReportExecutionUpdate::Succeeded { .. } => {
                        assert!(allow_writes, "A read-only replacement must reject writes.");
                        break;
                    }
                    ReportExecutionUpdate::Failed { message, .. } => {
                        assert!(!allow_writes, "A writable replacement must allow writes: {message}");
                        break;
                    }
                    ReportExecutionUpdate::QueryCancelled => panic!("The current session must not be retired."),
                    _ => {}
                }
            }
        }

        // Only the explicitly writable session should have changed persistent data.
        let verification = rusqlite::Connection::open(&path).unwrap();
        let count: i64 = verification.query_row("SELECT COUNT(*) FROM entries", [], |row| row.get(0)).unwrap();
        assert_eq!(count, 1, "Revoking access must prevent subsequent inserts.");
        drop(verification);
        manager.retire_connection(profile.id);
        std::fs::remove_file(path).unwrap();
    }

    use super::{
        ConnectionBatchGateStateV1, ConnectionManager, ConnectionQueryBatchQueueV1,
        ConnectionQueryWorkItemV1, profile_fingerprint,
    };
    use crate::query_execution::{ExecutableQuery, ReportExecutionUpdate};
    use crate::state::{ConnectionFieldValue, ConnectionProfile, ConnectionType};
    use std::sync::mpsc;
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
            allow_writes: false,
            supports_schemas: false,
            schemas: Vec::new(),
            schemas_fetched: false,
        }
    }

    /// Builds one in-memory batch work item for queue-level tests.
    fn batch_work_item(index: usize, connection_name: &str) -> ConnectionQueryWorkItemV1 {
        let (response_sender, _response_receiver) = mpsc::channel();
        ConnectionQueryWorkItemV1 {
            report_id: 44,
            execution_token: 55,
            connection_name: connection_name.to_string(),
            query_index: index,
            query: super::ApprovedQuery::for_test(ExecutableQuery {
                sql: format!("select {index}"),
                params: Vec::new(),
            }),
            response_sender,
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
            super::ApprovedQuery::for_test(ExecutableQuery {
                sql: String::from("select 1"),
                params: Vec::new(),
            }),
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
            super::ApprovedQuery::for_test(ExecutableQuery {
                sql: String::from("select 1"),
                params: Vec::new(),
            }),
        );
        let event = receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("Removed connection should cancel stale queued work promptly.");

        assert!(
            matches!(event.update, ReportExecutionUpdate::QueryCancelled),
            "Removed connections should report query cancellation, not an execution failure."
        );
    }

    #[test]
    fn enqueue_report_execution_batch_enforces_the_default_concurrency_limit() {
        /*
         * The batch queue should only expose as many active slots as the
         * shared default limit allows. Anything past that limit must remain
         * queued until one of the active jobs finishes.
         */
        let mut queue = ConnectionQueryBatchQueueV1::new(
            super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
        );
        queue.mark_open();
        for index in 0..(super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION + 2) {
            queue.enqueue(batch_work_item(index, "Warehouse A"));
        }

        let started_work_items = queue.drain_ready_work_items();

        assert_eq!(
            started_work_items.len(),
            super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
            "The queue should only start the configured number of queries at once."
        );
        assert_eq!(
            queue.active_queries,
            super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
            "The active query count should match the configured concurrency cap."
        );
        assert_eq!(
            queue.queued_queries.len(),
            2,
            "The remaining queries should stay queued until a slot opens up."
        );
    }

    #[test]
    fn enqueue_report_execution_batch_keeps_batches_isolated_by_connection() {
        /*
         * Each connection needs its own batch queue. A busy queue for one
         * connection must not consume the active slots of another connection.
         */
        let mut warehouse_a = ConnectionQueryBatchQueueV1::new(
            super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
        );
        let mut warehouse_b = ConnectionQueryBatchQueueV1::new(
            super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
        );
        warehouse_a.mark_open();
        warehouse_b.mark_open();

        for index in 0..(super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION + 1) {
            warehouse_a.enqueue(batch_work_item(index, "Warehouse A"));
            warehouse_b.enqueue(batch_work_item(index, "Warehouse B"));
        }

        let started_a = warehouse_a.drain_ready_work_items();
        let started_b = warehouse_b.drain_ready_work_items();

        assert_eq!(
            started_a.len(),
            super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
            "The first connection batch should start up to its own limit."
        );
        assert_eq!(
            started_b.len(),
            super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
            "The second connection batch should start up to its own limit."
        );
        assert_eq!(
            warehouse_a.active_queries,
            super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
            "The first batch should keep its own active count."
        );
        assert_eq!(
            warehouse_b.active_queries,
            super::super::DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION,
            "The second batch should keep its own active count."
        );
        assert_eq!(
            warehouse_a.queued_queries.len(),
            1,
            "The first batch should keep one query queued after filling its own slots."
        );
        assert_eq!(
            warehouse_b.queued_queries.len(),
            1,
            "The second batch should keep one query queued after filling its own slots."
        );
        assert!(matches!(
            warehouse_a.gate_state,
            ConnectionBatchGateStateV1::Open
        ));
        assert!(matches!(
            warehouse_b.gate_state,
            ConnectionBatchGateStateV1::Open
        ));
    }
}
