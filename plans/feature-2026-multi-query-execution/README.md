# Plan: Multi-Query Execution

Branch: `feature/2026-multi-query-execution`
Plan folder: `plans/feature-2026-multi-query-execution/`

## Implementation state

Startup checks: complete
Default branch: main
Feature branch: feature/2026-multi-query-execution
Started from: 7b7acf3235204e5ff2c78f29772196770f13de45

## Implementation Context

- Language: Rust
- Runtime: Native desktop application
- UI framework: relm4
- UI toolkit: GTK4
- Package manager: Cargo
- Test runner: `cargo test`
- E2E test runner: None
- Build command: `cargo build`
- Unit test command: `cargo test`
- Typecheck command: None
- Lint command: Unknown
- Application entry point: `src/main.rs`
- Main source directory: `src/`
- Test file convention: in-module `#[cfg(test)]` unit tests, plus any needed integration tests under `tests/`

## Instructions for Implementing Agent

Implement this plan one ticket at a time.

1. Start with the first unchecked ticket listed under the first incomplete milestone.
2. Open and read only that ticket file.
3. Do not read ahead to later ticket files unless the current ticket explicitly names another ticket as a dependency.
4. Implement only the changes described in the current ticket.
5. Keep each ticket to at most three related changes total. If a ticket needs more than three related changes, split it before implementation instead of expanding the scope.
6. Run the verification steps listed in the current ticket's `# Verification` section.
7. If every verification step passes, update this README by changing that ticket's checklist marker from `[ ]` to `[x]`.
8. Move to the next unchecked ticket in the order listed here.
9. Do not skip tickets.
10. Do not implement multiple tickets at once.

If verification fails, do not check off the ticket. Fix the current ticket until its verification steps pass, but only if the fix is within the explicit scope of the current ticket.

If verification cannot be made to pass without going beyond the current ticket, stop work and notify the user.

## Failure Handling

If a verification step fails, fix the failure only if the fix is within the explicit scope of the current ticket.

Do not make unrelated changes to force verification to pass.

Do not delete, disable, or weaken tests unless the current ticket explicitly instructs you to update or remove those specific tests.

Do not delete source files, remove functionality, relax type safety, disable lint rules, or change build/test configuration unless the current ticket explicitly requires it.

If verification cannot be made to pass without going beyond the current ticket, stop and notify the user. Include:

- The ticket file being implemented
- The verification command or manual check that failed
- The failure output or observed failure
- The files you believe would need changes
- Why those changes are outside the current ticket

## Milestones

### Milestone 1: Shared batch contracts and helpers

Create the shared batch execution types, batch view model storage, and label helpers that both the backend scheduler and the popup UI will use.

- [x] `tickets/1a-add-connection-section-contract.md`
- [x] `tickets/1b-add-query-row-contract.md`
- [x] `tickets/1c-add-batch-view-model-and-limit.md`
- [x] `tickets/1d-add-connection-grouping-helper.md`
- [x] `tickets/1e-add-label-truncation-helper.md`

### Milestone 2: Backend concurrent execution per connection

Split report execution into connection-local batches, enforce the per-connection concurrency limit, and keep the gate/reconnect behavior intact.

- [x] `tickets/2a-partition-execution-into-batches.md`
- [x] `tickets/2b-add-connection-batch-queue.md`
- [x] `tickets/2c-add-failure-policy-contract.md`
- [x] `tickets/2d-apply-batch-failure-policy.md`

### Milestone 3: Batch progress popup UI

Replace the single-query execution card with one batch card that shows per-connection status lines and per-query status rows.

- [x] `tickets/3a-build-batch-card-shell.md`
- [x] `tickets/3b-build-batch-query-rows.md`
- [x] `tickets/3c-wire-batch-card-into-overlay.md`
- [x] `tickets/3d-convert-gtk-tests-to-gtk-test.md`

### Milestone 4: Mixed-connection routing and progress cleanup

Keep mixed-connection reports routed to their saved backends, make the failure overlay background opaque, and advance completed query rows to success in the batch popup.

- [x] `tickets/4a-fix-mixed-connection-execution-and-opaque-error-card.md`
- [x] `tickets/4b-mark-completed-query-rows-as-succeeded.md`
- [x] `tickets/4c-update-batch-progress-status-text.md`

### Milestone 5: Solid error dialog backgrounds

Make the remaining query-related error dialogs and the batch error overlay use a solid opaque background so they do not show report content through the window chrome.

- [x] `tickets/5a-shared-error-dialog-background-helper.md`
- [x] `tickets/5b-apply-error-dialog-background-to-manage-and-about-windows.md`
- [x] `tickets/5c-apply-error-dialog-background-to-sql-validation-popup.md`
- [x] `tickets/5d-make-batch-error-overlay-opaque.md`

### Milestone 6: Cleanup and polish

Tighten the remaining implementation details called out during code review without changing user-facing behavior.

- [x] `tickets/6a-simplify-label-truncation-helper.md`
- [x] `tickets/6b-remove-noop-report-borrows.md`
- [x] `tickets/6c-flatten-batch-failure-policy-flow.md`
- [x] `tickets/6d-reduce-batch-queue-locking.md`

### Milestone 7: Final verification

Run the broad verification pass after the batch execution, UI, mixed-connection cleanup, and error dialog background tickets are complete.

- [x] `tickets/7a-final-verification.md`

## Notes

- The backend default maximum concurrent queries per connection is hard-coded for now and must be defined in one shared place as a constant imported by the scheduler and UI layers.
- The truncation helper must preserve both the connection name and the query name as much as possible, using the alternating reduction rule described in the tickets.
- Batch-local failures must only fail the remaining queued queries in the same batch. A separate batch must reconnect and authenticate independently.
