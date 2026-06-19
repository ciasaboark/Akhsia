# Ticket: Partition report execution into connection-local batches

Depends on: `tickets/1d-add-connection-grouping-helper.md`, `tickets/1c-add-batch-view-model-and-limit.md`

## Summary

Change report execution startup so the ordered query list is partitioned into connection-local batches before any query is dispatched. The app must treat each database connection as its own queue key so later tickets can run up to the per-connection concurrency limit without losing the existing execution order rules.

The current code still builds one report-wide pending queue and advances it one query at a time. That cannot represent connection-local batches or a batch view model with per-connection rows.

## Current Behavior

`src/app.rs` still initializes one report-wide `VecDeque<usize>` of pending queries and advances it one query at a time. The app does not yet carry connection-name context through the execution event path, and it does not seed a batch view model with queued query rows.

## Desired Behavior

After this ticket lands:

- report execution must partition the ordered query list into per-connection queues
- each queue must be keyed by report id, execution token, and connection name
- the app must carry `connection_name` and `query_index` through the execution event path so later concurrency tickets can identify which row an update belongs to
- the app must seed the batch view model on execution start with queued rows for every query in the batch
- the existing table-layout special ordering must still determine the execution order before grouping by connection

## Implementation Inventory

### Files to Change

- `src/query_execution/mod.rs`
  1. Add `connection_name: String` and `query_index: usize` to `ReportExecutionEvent`.
  2. Keep the existing `report_id`, `execution_token`, and `update` fields unchanged.

- `src/app.rs`
  1. Replace the single report-wide pending query queue with per-connection batch queues keyed by `(report_id, execution_token, connection_name)`.
  2. Update `start_report_execution` to group the ordered queries by connection before dispatching them.
  3. Update `enqueue_next_report_query_execution` so it pops work from the matching connection-local queue and seeds `query_execution_batch_state` with queued and running row statuses.

- `src/query_execution/connection_manager.rs`
  1. Carry the connection name and query index through queued worker requests.
  2. Include the same connection and query context in cancel and timeout events.
  3. Update the connection-worker enqueue tests to use the new call signature.

- `src/query_execution/odbc.rs`
  1. Pass the connection name and query index through every `ReportExecutionEvent` emitted by the ODBC row-stream reader.
  2. Update the ODBC execution helper signature so the caller can supply that context.

- `src/query_execution/sqlite.rs`
  1. Pass the connection name and query index through every `ReportExecutionEvent` emitted by the SQLite row-stream reader.
  2. Update the SQLite execution helper and its targeted test to use the new call signature.

### Types, Classes, and Functions

#### Update

- `ReportExecutionEvent` in `src/query_execution/mod.rs`
  - Kind: struct
  - Current signature: `pub(crate) struct ReportExecutionEvent { report_id, execution_token, update }`
  - New signature: `pub(crate) struct ReportExecutionEvent { report_id, execution_token, connection_name, query_index, update }`
  - Required changes:
    1. Add `connection_name: String`.
    2. Add `query_index: usize`.
    3. Keep the existing execution token and update payload unchanged.
  - Behavior to preserve:
    - The event must still identify the report and stale-execution token exactly as before.

- `start_report_execution` in `src/app.rs`
  - Kind: method
  - Current signature: `fn start_report_execution(&mut self, report_id: u64, sender: &ComponentSender<Self>)`
  - New signature: unchanged
  - Required changes:
    1. Compute the scheduler order exactly as it does now.
    2. Group the ordered query indices by connection name before inserting them into the pending batch map.
    3. Initialize the batch view model rows so queued queries are visible before the first worker update arrives.
  - Behavior to preserve:
    - The existing table-layout refresh order rules and the execution token logic.

- `enqueue_next_report_query_execution` in `src/app.rs`
  - Kind: method
  - Current signature: `fn enqueue_next_report_query_execution(&mut self, report_id: u64, execution_token: u64, sender: &ComponentSender<Self>) -> bool`
  - New signature: unchanged
  - Required changes:
    1. Pop the next query from the connection-local queue that matches the current connection name.
    2. Update the batch view model row status for the query that is about to run.
    3. Pass the connection name and query index through to the worker dispatch path.
  - Behavior to preserve:
    - The existing failure-before-enqueue handling for missing connections and missing report definitions.

- `ConnectionManager::enqueue_report_execution` in `src/query_execution/connection_manager.rs`
  - Kind: method
  - Current signature: `pub(crate) fn enqueue_report_execution(&self, report_id: u64, execution_token: u64, connection_name: String, query_index: usize, connection_profile: ConnectionProfile, query: ExecutableQuery) -> Receiver<ReportExecutionEvent>`
  - New signature: unchanged
  - Required changes:
    1. Carry the connection name and query index into the queued work item.
    2. Preserve the existing connection-profile worker lookup and timeout behavior.
  - Behavior to preserve:
    - Dead or removed workers still return a cancellation-style event.

- `ConnectionManager::enqueue_report_execution_with_timeout` in `src/query_execution/connection_manager.rs`
  - Kind: method
  - Current signature: `pub(crate) fn enqueue_report_execution_with_timeout(&self, report_id: u64, execution_token: u64, connection_name: String, query_index: usize, connection_profile: ConnectionProfile, query: ExecutableQuery, timeout: Duration) -> Receiver<ReportExecutionEvent>`
  - New signature: unchanged
  - Required changes:
    1. Include the connection name and query index in fallback cancel events.
    2. Preserve the existing timeout deadline behavior.
  - Behavior to preserve:
    - Zero-timeout and stale-worker behavior still fail immediately.

- `execute_query_on_connection` in `src/query_execution/sqlite.rs`
  - Kind: function
  - Current signature: `pub(crate) fn execute_query_on_connection(connection: &Connection, query: &ExecutableQuery, sender: &mpsc::Sender<ReportExecutionEvent>, report_id: u64, execution_token: u64, connection_name: &str, query_index: usize) -> Result<usize, String>`
  - New signature: unchanged
  - Required changes:
    1. Include the supplied connection name and query index in every emitted event.
    2. Preserve the existing row-chunk streaming behavior.
  - Behavior to preserve:
    - The first `Started` event still arrives before any row chunks.

- `execute_query_on_connection` in `src/query_execution/odbc.rs`
  - Kind: function
  - Current signature: `pub(crate) fn execute_query_on_connection(connection: &odbc_api::Connection<'_>, query: &ExecutableQuery, sender: &mpsc::Sender<ReportExecutionEvent>, report_id: u64, execution_token: u64, connection_name: &str, query_index: usize) -> Result<usize, String>`
  - New signature: unchanged
  - Required changes:
    1. Include the supplied connection name and query index in every emitted event.
    2. Preserve the existing `Connecting`, `Started`, `RowsChunk`, `Succeeded`, and `Failed` event sequence.
  - Behavior to preserve:
    - Streaming rows still uses the existing ODBC batch reader.

### Tests

#### Create

- Test file: `src/app.rs`
  - Test name: `start_report_execution_partitions_queries_by_connection_before_dispatch`
  - Test type: unit
  - Setup:
    - Build a report with at least two queries that use different connection names and an execution order that is not already grouped.
  - Action:
    - Call `start_report_execution`.
  - Expect:
    - The pending queues are keyed by connection name.
    - The queued query order within each connection matches the scheduler order.
    - The batch view model is initialized with queued rows for all queries in the batch.
  - Mocks/fixtures:
    - Minimal open-report fixtures and a test sender.
  - Existing behavior to preserve:
    - Existing prompt, schema, and connection guard behavior still blocks execution before queueing.

#### Update

- Test file: `src/query_execution/connection_manager.rs`
  - Existing test name: `queued_query_can_timeout_before_connection_work_starts`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Pass the connection name and query index into the timeout enqueue helper call.
    2. Preserve the existing assertion that the timeout event arrives promptly.
  - Expect:
    - The test continues to verify zero-timeout behavior without connecting.
  - Existing behavior to preserve:
    - The test still proves the queued query times out before worker execution begins.

- Test file: `src/query_execution/connection_manager.rs`
  - Existing test name: `removed_connection_rejects_late_enqueued_queries_as_cancelled`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Pass the connection name and query index into the enqueue helper call.
    2. Preserve the existing assertion that removed connections produce a cancellation event.
  - Expect:
    - The test continues to verify stale work is rejected after retirement.
  - Existing behavior to preserve:
    - Removed connections still cancel delayed work instead of recreating a worker.

- Test file: `src/query_execution/sqlite.rs`
  - Existing test name: `sqlite_execution_binds_prompt_parameters`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Pass the connection name and query index into the SQLite execution helper.
    2. Preserve the existing assertion that the quoted-name row is fetched successfully.
  - Expect:
    - The test continues to prove prompt values are bound into the SQLite query.
  - Existing behavior to preserve:
    - The query still returns exactly one matching row.

## Implementation Instructions

1. Update the report-execution event contract first so later backend tickets can identify both the connection and the query row being updated.
2. Partition the app's pending execution state by connection name instead of by report alone.
3. Seed the batch view model with queued rows before the first worker result arrives.
4. Preserve the existing scheduler order helpers and the existing execution-token stale-update filter.

## Acceptance Criteria

- [x] Report execution is partitioned into connection-local queues.
- [x] Execution events carry both the connection name and the query index.
- [x] The app seeds the batch view model with queued rows at execution start.
- [x] The existing scheduler order behavior is preserved.
- [x] The partitioning test passes.

## Out of Scope

- Do not add the connection worker concurrency cap yet.
- Do not add the failure policy yet.
- Do not change the popup UI yet.
- Do not change the table-layout order helpers yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted app tests:
   `cargo test app:: -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
