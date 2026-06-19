# Ticket: Update batch progress status text

Depends on: `tickets/1a-add-connection-section-contract.md`, `tickets/1b-add-query-row-contract.md`, `tickets/1c-add-batch-view-model-and-limit.md`, `tickets/1d-add-connection-grouping-helper.md`, `tickets/1e-add-label-truncation-helper.md`, `tickets/2a-partition-execution-into-batches.md`, `tickets/2b-add-connection-batch-queue.md`, `tickets/2c-add-failure-policy-contract.md`, `tickets/2d-apply-batch-failure-policy.md`, `tickets/3a-build-batch-card-shell.md`, `tickets/3b-build-batch-query-rows.md`, `tickets/3c-wire-batch-card-into-overlay.md`, `tickets/3d-convert-gtk-tests-to-gtk-test.md`, `tickets/4a-fix-mixed-connection-execution-and-opaque-error-card.md`, `tickets/4b-mark-completed-query-rows-as-succeeded.md`

## Summary

The batch popup already has fields for a current status line and per-connection status text, but the runtime leaves them stuck at the initial "Preparing query batch" and "Queued" values for most of execution. That makes the popup look static even while queries are connecting and running.

This ticket keeps the batch progress text in sync with the current execution phase so the popup shows live progress instead of only the initial seed state.

## Current Behavior

`partition_report_execution_batches(...)` seeds the batch view model with `status_message = "Preparing query batch"` and each connection section with `status_text = "Queued"` / `status = Closed`. After that, `apply_execution_update(...)` updates row failures and skips, but it does not update the batch message or the connection section text for the normal progress path.

## Desired Behavior

After this ticket lands:

- When a query begins connecting, the batch status line must change to `Connecting to <host>` and the matching connection section must change to `Connecting to <host>` with `status = Opening`.
- When the backend reports that a query has started or is streaming rows, the batch status line must change to `Running queries...` and the matching connection section must change to `Running queries...` with `status = Open`.
- When a query succeeds and its connection still has more work queued in the same batch, the batch status line must change to `Fetching remaining queries` and the matching connection section must change to `Running remaining queries` with `status = Open`.
- When a connection batch drains completely, its connection section must show `Connected` with `status = Open` until the popup is cleared.
- The existing failure-path status updates from ticket `4a` and the query-row success updates from ticket `4b` must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Add a private helper that updates the batch view model's `status_message` and the matching connection section text/status for one execution phase.
  2. Call that helper from the `ReportExecutionUpdate::Connecting`, `Started`, `RowsChunk`, and `Succeeded` branches in `apply_execution_update`.
  3. Preserve the existing failure, skip, and cancellation handling unchanged.

- `src/app.rs` tests
  1. Add a regression test that seeds a batch view model and asserts that the connection section text and batch status message change when a query transitions through connecting and running states.
  2. Keep the existing batch row status tests from ticket `4b` unchanged.

### Types, Classes, and Functions

#### Create

- `update_batch_progress_status(...)` in `src/app.rs`
  - Kind: function
  - Signature: `fn update_batch_progress_status(batch_state: &mut Option<QueryExecutionBatchViewModelV1>, connection_name: &str, status_message: String, section_status_text: String, section_status: QueryExecutionConnectionStatusV1) -> bool`
  - Visibility/export: private
  - Inputs:
    - `batch_state`: the current batch popup state, if one exists
    - `connection_name`: the connection whose progress changed
    - `status_message`: the new popup-wide status line
    - `section_status_text`: the new status text for the matching connection section
    - `section_status`: the new connection status enum for the matching connection section
  - Output/return value:
    - `true` when a matching section was found and updated
    - `false` when no matching section exists or the batch popup is already gone
  - Behavior:
    - Update `batch_state.status_message` to the supplied popup-wide message.
    - Find the first connection section whose `connection_name` matches the supplied connection name.
    - Update that section's `status_text` and `status`.
    - Leave every other connection section unchanged.
  - Errors/exceptions:
    - Must not throw
  - Usage:
    - Called from `apply_execution_update` while a query is connecting or running.

#### Update

- `apply_execution_update(...)` in `src/app.rs`
  - Kind: function
  - Current signature: `fn apply_execution_update(&mut self, event: ReportExecutionEvent, sender: &ComponentSender<Self>)`
  - New signature: unchanged
  - Required changes:
    1. Call `update_batch_progress_status(...)` when a query is connecting or streaming rows.
    2. Keep the batch progress text aligned with the active execution phase.
    3. Preserve the existing failure, skipped-row, and cancellation behavior.

### Tests

#### Create

- Test file: `src/app.rs`
  - Test name: `update_batch_progress_status_updates_the_matching_connection_section`
  - Test type: unit
  - Setup:
    - Build a `QueryExecutionBatchViewModelV1` with at least one connection section and one query row.
    - Seed the batch status message with the initial "Preparing query batch" text.
  - Action:
    - Call `update_batch_progress_status(...)` for a connecting state and then for a running state.
  - Expect:
    - The batch status message changes to the supplied progress text.
    - The matching connection section text and status enum change to the expected values.
  - Mocks/fixtures:
    - Use an in-memory `QueryExecutionBatchViewModelV1` value only.
  - Existing behavior to preserve:
    - Ticket `4b` still verifies the success icon transition on completed rows.

## Implementation Instructions

1. In `src/app.rs`, add a helper that updates the popup-wide progress text and the matching connection section status text/state for the current execution phase.
2. Update `apply_execution_update(...)` so the connecting and running branches keep the batch popup text current instead of leaving the initial seed values in place.
3. Keep the helper limited to the current connection section so unrelated batches remain untouched.
4. Add a unit test that proves the popup text and connection section text update during the connect/run phases.
5. Do not change the mixed-connection routing fix, the success-row icon update, or the error overlay styling in this ticket.

## Acceptance Criteria

- [x] The popup status line changes away from `Preparing query batch` while queries are executing.
- [x] The matching connection section shows current progress text instead of staying on `Queued`.
- [x] The existing success-row and failure-row behavior still works as expected.

## Out of Scope

- Do not redesign the popup layout.
- Do not change the query status icons.
- Do not change query scheduling or batching.
- Do not change failure handling.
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
   - Open a report with at least one connection batch that takes noticeable time to connect or run.
   - Trigger execution.
   - Confirm the popup status line changes away from `Preparing query batch` while the batch is running.
   - Confirm the matching connection section shows current progress text instead of remaining on `Queued`.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
