# Ticket: Reduce repeated locking in the batch queue pump

Depends on: `tickets/2b-add-connection-batch-queue.md`

## Summary

`pump_connection_batch_queue(...)` in `src/query_execution/connection_manager.rs` currently locks the same batch queue multiple times per pump loop. That is correct but harder to follow and more lock-heavy than it needs to be for draining ready work.

This ticket keeps the same queue semantics but restructures the pump so it acquires the queue lock once per pump pass, drains every immediately runnable work item, and then dispatches the collected work outside the lock.

## Current Behavior

`pump_connection_batch_queue(...)` repeatedly:

- locks the batch queue
- pops one ready work item
- unlocks the queue
- locks the queue again to check whether it is drained

That repeated lock/unlock pattern is unnecessary because the queue already exposes a `drain_ready_work_items()` helper.

## Desired Behavior

After this ticket lands:

- `pump_connection_batch_queue(...)` must obtain the queue lock once per pump pass.
- The function must drain every ready work item that can start immediately, then spawn workers after the lock is released.
- The queue-drained removal behavior must remain unchanged.
- The per-connection concurrency limit and active-query accounting must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/query_execution/connection_manager.rs`
  1. Rewrite `pump_connection_batch_queue(...)` so it drains ready work items from a single queue lock instead of locking on every loop iteration.
  2. Use the existing `ConnectionQueryBatchQueueV1::drain_ready_work_items()` helper, or an equivalent single-lock drain, to collect runnable work items.
  3. Preserve the queue-drained removal behavior and the concurrency accounting.

### Types, Classes, and Functions

#### Update

- `pump_connection_batch_queue(...)` in `src/query_execution/connection_manager.rs`
  - Kind: method
  - Current signature: `fn pump_connection_batch_queue(&self, connection_profile: ConnectionProfile, batch_queue: Arc<Mutex<ConnectionQueryBatchQueueV1>>)`
  - New signature: unchanged
  - Required changes:
    1. Drain all ready work items under a single lock instead of looping with repeated locks.
    2. Check the drained state once after draining, before spawning workers.
    3. Spawn the collected work items after the lock is released.

### Tests

None. Existing `connection_manager` queue tests already cover the concurrency and isolation behavior that must remain unchanged.

## Implementation Instructions

1. Use the existing `drain_ready_work_items()` queue helper if possible.
2. Keep the queue-removal behavior when the batch is fully drained.
3. Do not change the active-query accounting or the concurrency limit.
4. Do not change any worker spawn behavior other than when the lock is held.

## Acceptance Criteria

- [x] The pump function no longer locks the same batch queue repeatedly in one drain pass.
- [x] Ready work items still start in the same order.
- [x] Batch isolation and concurrency limits remain unchanged.

## Out of Scope

- Do not change the queue data model.
- Do not change query execution ordering.
- Do not change failure-policy handling.
- Do not change the batch popup UI.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted connection-manager tests:
   `cargo test query_execution::connection_manager -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
