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

## Implementation Instructions

1. Update the report-execution event contract first so later backend tickets can identify both the connection and the query row being updated.
2. Partition the app's pending execution state by connection name instead of by report alone.
3. Seed the batch view model with queued rows before the first worker result arrives.
4. Preserve the existing scheduler order helpers and the existing execution-token stale-update filter.

## Acceptance Criteria

- [ ] Report execution is partitioned into connection-local queues.
- [ ] Execution events carry both the connection name and the query index.
- [ ] The app seeds the batch view model with queued rows at execution start.
- [ ] The existing scheduler order behavior is preserved.
- [ ] The partitioning test passes.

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
