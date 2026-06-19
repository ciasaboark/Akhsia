# Ticket: Add the connection batch queue

Depends on: `tickets/2a-partition-execution-into-batches.md`, `tickets/1c-add-batch-view-model-and-limit.md`

## Summary

Add the connection-local worker queue that can run up to the shared default concurrency limit once the gate is open. This ticket makes `ConnectionManager` own a queue of work items for one connection and drain that queue in parallel up to the configured limit.

The current `ConnectionManager` still accepts a single query work item at a time. It does not have a connection-local queue, a gate-state machine, or a per-connection concurrency cap.

## Current Behavior

`src/query_execution/connection_manager.rs` still drives one queued `QueryWorkItem` per connection worker command. The worker launches work serially and has no connection-local active-query counter or queue object.

## Desired Behavior

After this ticket lands:

- `ConnectionManager` must own a connection-local queue for queued and active queries
- each connection worker must open or reuse the backend connection before queries begin
- once the gate is open, the worker must be able to run up to `DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION` queries in flight for that connection
- the queue must keep the queued work items in the order they were submitted

## Implementation Inventory

### Files to Change

- `src/query_execution/connection_manager.rs`
  1. Add `ConnectionQueryBatchQueueV1`.
  2. Add `ConnectionQueryWorkItemV1`.
  3. Add `ConnectionBatchGateStateV1` and the new batch enqueue/dispatch path that drains up to the shared concurrency limit.

- `src/query_execution/mod.rs`
  1. Re-export the connection batch queue contract so later tickets can call it from `crate::query_execution`.

### Types, Classes, and Functions

#### Create

- `ConnectionQueryBatchQueueV1` in `src/query_execution/connection_manager.rs`
  - Kind: struct
  - Signature: `struct ConnectionQueryBatchQueueV1 { ... }`
  - Visibility/export: `pub(crate)` so `src/query_execution/mod.rs` can re-export the contract for later tickets.
  - Fields:
    - `queued_queries: VecDeque<ConnectionQueryWorkItemV1>`
    - `active_queries: usize`
    - `max_concurrent_queries: usize`
    - `gate_state: ConnectionBatchGateStateV1`
  - Behavior:
    - Owns the queued and active query slots for one connection.

- `ConnectionQueryWorkItemV1` in `src/query_execution/connection_manager.rs`
  - Kind: struct
  - Signature: `struct ConnectionQueryWorkItemV1 { ... }`
  - Visibility/export: `pub(crate)` so `src/query_execution/mod.rs` can re-export the contract for later tickets.
  - Fields:
    - `report_id: u64`
    - `execution_token: u64`
    - `connection_name: String`
    - `query_index: usize`
    - `query: ExecutableQuery`
    - `response_sender: Sender<ReportExecutionEvent>`
  - Behavior:
    - Represents one queued query inside a connection-local batch.

- `ConnectionBatchGateStateV1` in `src/query_execution/connection_manager.rs`
  - Kind: enum
  - Signature: `enum ConnectionBatchGateStateV1 { ... }`
  - Visibility/export: `pub(crate)` so `src/query_execution/mod.rs` can re-export the contract for later tickets.
  - Variants:
    - `Closed`
    - `Opening`
    - `Open`
  - Behavior:
    - Tracks whether the connection has to reconnect or authenticate before queries can start.

#### Update

- `ConnectionManager` in `src/query_execution/connection_manager.rs`
  - Kind: struct
  - Current signature: `pub(crate) struct ConnectionManager { ... }`
  - New signature: unchanged
  - Required changes:
    1. Add a new batch enqueue path that accepts the per-connection work items.
    2. Keep the existing worker registry and retirement behavior unchanged.
    3. Drain queued work up to the default concurrency limit once the gate is open.
  - Behavior to preserve:
    - Existing connection open, close, and retire behavior.

- `ConnectionManager::enqueue_report_execution_batch` in `src/query_execution/connection_manager.rs`
  - Kind: method
  - Signature: `pub(crate) fn enqueue_report_execution_batch(&self, report_id: u64, execution_token: u64, connection_profile: ConnectionProfile, work_items: Vec<ConnectionQueryWorkItemV1>) -> Receiver<ReportExecutionEvent>`
  - Required changes:
    1. Accept one connection-local batch of work items.
    2. Launch at most `DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION` active queries at once for that connection.
    3. Keep queued work order stable when launching the next item.
  - Behavior to preserve:
    - The connection still opens or reuses a session before work begins.

### Tests

#### Create

- Test file: `src/query_execution/connection_manager.rs`
  - Test name: `enqueue_report_execution_batch_enforces_the_default_concurrency_limit`
  - Test type: unit
  - Setup:
    - Build a connection batch containing more work items than the default concurrency limit.
  - Action:
    - Call the new batch enqueue method.
  - Expect:
    - No more than the default number of queries becomes active at once.
  - Mocks/fixtures:
    - Lightweight query fixtures or test doubles.
  - Existing behavior to preserve:
    - Existing connection open/close behavior still works.

- Test file: `src/query_execution/connection_manager.rs`
  - Test name: `enqueue_report_execution_batch_keeps_batches_isolated_by_connection`
  - Test type: unit
  - Setup:
    - Build two independent connection batches with distinct connection profiles.
  - Action:
    - Enqueue both batches.
  - Expect:
    - The active slots for one connection batch do not consume the other batch's limit.
  - Mocks/fixtures:
    - Lightweight query fixtures or test doubles.
  - Existing behavior to preserve:
    - Existing connection open/close behavior still works.

## Implementation Instructions

1. Add the connection-local queue and gate-state types to the connection manager module.
2. Keep the queue order stable and cap the active queries at the imported default concurrency constant.
3. Preserve the existing worker retirement and reconnect behavior.
4. Add focused unit tests for both the concurrency cap and queue isolation.

## Acceptance Criteria

- [x] ConnectionManager owns a connection-local batch queue.
- [x] The queue launches at most the default number of active queries per connection.
- [x] Separate connection batches remain isolated from each other.
- [x] The connection-manager queue tests pass.

## Out of Scope

- Do not add the failure policy yet.
- Do not change the popup UI yet.
- Do not change the app-side batch partitioning logic yet.
- Do not add user-facing concurrency settings yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted connection-manager tests:
   `cargo test query_execution::connection_manager -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
