# Ticket: Mark completed query rows as succeeded

Depends on: `tickets/1a-add-connection-section-contract.md`, `tickets/1b-add-query-row-contract.md`, `tickets/1c-add-batch-view-model-and-limit.md`, `tickets/1d-add-connection-grouping-helper.md`, `tickets/1e-add-label-truncation-helper.md`, `tickets/2a-partition-execution-into-batches.md`, `tickets/2b-add-connection-batch-queue.md`, `tickets/2c-add-failure-policy-contract.md`, `tickets/2d-apply-batch-failure-policy.md`, `tickets/3a-build-batch-card-shell.md`, `tickets/3b-build-batch-query-rows.md`, `tickets/3c-wire-batch-card-into-overlay.md`, `tickets/3d-convert-gtk-tests-to-gtk-test.md`, `tickets/4a-fix-mixed-connection-execution-and-opaque-error-card.md`

## Summary

The batch popup already knows how to render a succeeded query row with a green checkmark, but the runtime never updates the row status when a query finishes successfully. As a result, the row keeps showing the spinner until the entire batch is cleared, even though the query result has already been saved and later queries are still running.

This ticket updates the batch execution state so a finished query row changes from spinner to checkmark as soon as the success event arrives.

## Current Behavior

When `ReportExecutionUpdate::Succeeded` arrives, the app stores the query result and advances the overall report state, but it does not update `query_execution_batch_state.query_rows` for that connection/query pair. The popup therefore keeps rendering the completed query row as queued or running until the batch card disappears.

## Desired Behavior

After this ticket lands:

- When a query succeeds, the matching row in `query_execution_batch_state.query_rows` must change to `QueryExecutionQueryStatusV1::Succeeded`.
- The matching row must be found using the row's connection name and query name.
- Other rows in the same batch must keep their current status.
- The existing failure and skipped-row behavior must remain unchanged.
- The batch popup must therefore show the green success icon for a completed query while later queries in the same batch can still be running.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Add a private helper that finds the matching batch row for one successful query and updates that row's status to `QueryExecutionQueryStatusV1::Succeeded`.
  2. Call that helper from the `ReportExecutionUpdate::Succeeded` branch inside `apply_execution_update`.
  3. Keep the existing failure and skipped-row handling unchanged.

- `src/app.rs` tests
  1. Add a regression test that seeds a batch view model with queued rows, applies a success update for one query, and asserts that only the matching row becomes `Succeeded`.
  2. Keep the existing batch-failure regression tests unchanged.

### Types, Classes, and Functions

#### Create

- `mark_batch_query_row_succeeded(...)` in `src/app.rs`
  - Kind: function
  - Signature: `fn mark_batch_query_row_succeeded(batch_state: &mut Option<QueryExecutionBatchViewModelV1>, connection_name: &str, query_name: &str) -> bool`
  - Visibility/export: private
  - Inputs:
    - `batch_state`: the current batch popup state, if one exists
    - `connection_name`: the connection name for the completed query
    - `query_name`: the completed query's display name
  - Output/return value:
    - `true` when a matching row was found and updated
    - `false` when no matching row existed or the batch popup is already gone
  - Behavior:
    - Search the batch rows in their existing order.
    - Match the first row whose `connection_name` and `query_name` both equal the supplied values.
    - Update that row to `QueryExecutionQueryStatusV1::Succeeded`.
    - Leave every other row unchanged.
  - Errors/exceptions:
    - Must not throw
  - Usage:
    - Called from `apply_execution_update` after a query succeeds.

#### Update

- `apply_execution_update(...)` in `src/app.rs`
  - Kind: function
  - Current signature: `fn apply_execution_update(&mut self, event: ReportExecutionEvent, sender: &ComponentSender<Self>)`
  - New signature: unchanged
  - Required changes:
    1. Call `mark_batch_query_row_succeeded(...)` when a query succeeds.
    2. Keep the result materialization and follow-up enqueue logic unchanged.
    3. Preserve the existing failure and cancellation code paths.

### Tests

#### Create

- Test file: `src/app.rs`
  - Test name: `mark_batch_query_row_succeeded_updates_only_the_matching_row`
  - Test type: unit
  - Setup:
    - Build a `QueryExecutionBatchViewModelV1` with at least two query rows in the same batch.
    - Leave both rows in `Queued` status before the update.
  - Action:
    - Call `mark_batch_query_row_succeeded(...)` for one connection/query pair.
  - Expect:
    - The matching row becomes `QueryExecutionQueryStatusV1::Succeeded`.
    - The other row remains unchanged.
  - Mocks/fixtures:
    - Use an in-memory `QueryExecutionBatchViewModelV1` value only.
  - Existing behavior to preserve:
    - Failure and skipped-row status transitions remain covered by the existing batch-failure tests.

## Implementation Instructions

1. In `src/app.rs`, add a small private helper that finds the batch row matching a connection name and query name and marks it as succeeded.
2. Update the `ReportExecutionUpdate::Succeeded` branch in `apply_execution_update` to call the helper before the batch-state cleanup logic decides whether more queued work remains.
3. Make sure the helper only updates the matching row and leaves the rest of the batch view model unchanged.
4. Add a unit test in `src/app.rs` that proves only the matching row becomes `Succeeded`.
5. Do not change the batch failure policy, connection routing, or overlay styling as part of this ticket.

## Acceptance Criteria

- [x] A completed query row changes from spinner to green checkmark while later queries in the same batch are still running.
- [x] Only the completed row changes status when the success update arrives.
- [x] The existing failure and skip behavior still works exactly as before.

## Out of Scope

- Do not change query scheduling or batching.
- Do not change the failure overlay styling.
- Do not redesign the popup layout.
- Do not change query failure handling.
- Do not change the GTK test harness.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted app tests:
   `cargo test app::tests -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

3. Perform a manual UI check:
   - Start the app with `cargo run --bin akhsia`.
   - Open a report that has at least two queries in the same connection batch.
   - Trigger execution and wait for the first query to finish while later queries are still pending.
   - Confirm the completed query row changes from spinner to green checkmark.
   - Confirm later rows in the same batch remain in spinner or queued states until they complete.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
