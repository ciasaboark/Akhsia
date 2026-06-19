# Ticket: Final verification for multi-query execution

Depends on: `tickets/1a-add-connection-section-contract.md`, `tickets/1b-add-query-row-contract.md`, `tickets/1c-add-batch-view-model-and-limit.md`, `tickets/1d-add-connection-grouping-helper.md`, `tickets/1e-add-label-truncation-helper.md`, `tickets/2a-partition-execution-into-batches.md`, `tickets/2b-add-connection-batch-queue.md`, `tickets/2c-add-failure-policy-contract.md`, `tickets/2d-apply-batch-failure-policy.md`, `tickets/3a-build-batch-card-shell.md`, `tickets/3b-build-batch-query-rows.md`, `tickets/3c-wire-batch-card-into-overlay.md`, `tickets/3d-convert-gtk-tests-to-gtk-test.md`, `tickets/4a-fix-mixed-connection-execution-and-opaque-error-card.md`, `tickets/4b-mark-completed-query-rows-as-succeeded.md`, `tickets/4c-update-batch-progress-status-text.md`, `tickets/5a-shared-error-dialog-background-helper.md`, `tickets/5b-apply-error-dialog-background-to-manage-and-about-windows.md`, `tickets/5c-apply-error-dialog-background-to-sql-validation-popup.md`, `tickets/5d-make-batch-error-overlay-opaque.md`, `tickets/6a-simplify-label-truncation-helper.md`, `tickets/6b-remove-noop-report-borrows.md`, `tickets/6c-flatten-batch-failure-policy-flow.md`, `tickets/6d-reduce-batch-queue-locking.md`

## Summary

Run the repository-wide verification pass after the multi-query execution contracts, backend scheduling, popup UI, mixed-connection routing fix, error-dialog background cleanup, and implementation cleanup tickets are complete. This ticket must not add new product behavior.

## Current Behavior

The plan implementation tickets should have introduced the shared batch contracts, connection-local batching, failure-policy handling, the batch execution popup, the mixed-connection execution fix, the shared opaque error surfaces, and the cleanup pass for the remaining implementation issues. The completed work still needs a broad verification pass to make sure the pieces fit together.

## Desired Behavior

After this ticket lands:

- the full `cargo test` suite must pass
- the project must build successfully
- a manual UI check must confirm the new batch popup shows the title, connection lines, query rows, and row status icons
- a mixed-connection report must execute each query against its own saved backend connection

This ticket should not change product behavior. It only runs the broader verification pass for the completed plan.

## Implementation Inventory

### Files to Change

None expected.

### Types, Classes, and Functions

None.

### Tests

None expected. This ticket runs existing tests and verification commands only.

## Implementation Instructions

1. Do not change runtime behavior in this ticket.
2. Do not change tests unless this ticket explicitly lists the exact test to update.
3. Run the verification commands listed below.
4. If verification fails, only fix failures that are explicitly within the already completed ticket scope. If the fix would require new product behavior, stop and notify the user instead of expanding the plan.

## Acceptance Criteria

- [ ] `cargo test` passes.
- [ ] `cargo build` passes.
- [ ] The manual batch-popup UI check passes.

## Out of Scope

- Do not add new product behavior.
- Do not change backend scheduling.
- Do not redesign the popup UI.
- Do not add caching or optimization work.

# Verification

Run these checks after all prior tickets in the plan are complete:

1. Run the full test suite:
   `cargo test`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

3. Perform the manual UI check:
   - Start the application with `cargo run --bin akhsia`.
   - Open a report that uses at least two saved database connections.
   - Trigger report execution.
   - Confirm the popup shows the `Fetching Data` title.
   - Confirm the popup shows one status line per connection.
   - Confirm the popup shows one row per query.
   - Confirm long connection names are truncated before long query names.
   - Confirm queued and running rows show a spinner, succeeded rows show a green checkmark icon, and failed rows show a red x icon.
   - Confirm mixed-connection reports execute each query on its own backend connection.
   - Expect the popup to match the batch-card layout described in the earlier tickets.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
