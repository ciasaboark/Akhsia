# Ticket: Run rustfmt on audit cleanup changes

Depends on: `tickets/1b-backend-core-cleanup.md`, `tickets/1c-ui-shell-cleanup.md`, `tickets/1d-page-layout-mechanical-cleanup.md`, `tickets/1e-page-layout-renderer-cleanup.md`, `tickets/1f-structural-dialog-cleanup.md`, `tickets/1g-structural-page-layout-cleanup.md`

## Summary

Run `rustfmt` after the other audit cleanup tickets are complete. This is the last mechanical step in the audit cleanup plan and should normalize the final formatting across all files touched by the earlier cleanup tickets.

## Current Behavior

The audit run reports formatting diffs in `cargo fmt --check` output. Those diffs should be applied only after the warning and structural cleanup tickets have been completed.

## Desired Behavior

After this ticket is implemented:

- The files changed by the earlier audit cleanup tickets should be formatted consistently.
- `cargo fmt --check` should pass.
- No behavior changes should be introduced by formatting alone.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Apply rustfmt to the file if it was changed by the earlier cleanup tickets.
  2. Do not change any logic.

- `src/app_settings.rs`
  1. Apply rustfmt to the file if it was changed by the earlier cleanup tickets.
  2. Do not change any logic.

- `src/export/dialog.rs`
  1. Apply rustfmt to the file if it was changed by the earlier cleanup tickets.
  2. Do not change any logic.

- `src/query_execution/**/*.rs`
  1. Apply rustfmt to the files in this subtree that were changed by the earlier cleanup tickets.
  2. Do not change any logic.

- `src/report_storage.rs`
  1. Apply rustfmt to the file if it was changed by the earlier cleanup tickets.
  2. Do not change any logic.

- `src/state/**/*.rs`
  1. Apply rustfmt to the files in this subtree that were changed by the earlier cleanup tickets.
  2. Do not change any logic.

- `src/image_support.rs`
  1. Apply rustfmt to the file if it was changed by the earlier cleanup tickets.
  2. Do not change any logic.

- `src/akh_wrapper/**/*.rs`
  1. Apply rustfmt to the files in this subtree that were changed by the earlier cleanup tickets.
  2. Do not change any logic.

- `src/sql_completion/mod.rs`
  1. Apply rustfmt to the file if it was changed by the earlier cleanup tickets.
  2. Do not change any logic.

- `src/ui/**/*.rs`
  1. Apply rustfmt to the files in this subtree that were changed by the earlier cleanup tickets.
  2. Do not change any logic.

### Types, Classes, and Functions

None.

### Tests

#### Update

- Test file: `None`
  - Existing test name: `None`
  - New test name: `None`
  - Test type: other
  - Required changes:
    1. No test source changes are expected for this formatting ticket.
  - Expect:
    - The code should continue to compile and the existing tests should continue to pass.
  - Existing behavior to preserve:
    - All current application behavior.

## Implementation Instructions

1. Run `cargo fmt` only after the cleanup tickets are complete.
2. Do not make any logic changes in this ticket.
3. Format all Rust source files touched by the earlier audit cleanup tickets.
4. If `cargo fmt --check` still reports diffs, apply the formatter output only and do not expand the scope.

## Acceptance Criteria

- [ ] `cargo fmt --check` passes after formatting.
- [ ] No logic changes were introduced by the formatting pass.
- [ ] The existing tests still pass after formatting.

## Out of Scope

- Do not change behavior.
- Do not remove warnings.
- Do not introduce new cleanup work.
- Do not change test assertions.
- Do not make any non-formatting edits in this ticket.

# Verification

Run these checks after implementing this ticket:

1. Run the formatting check:
   `cargo fmt --check`
   - Expect the command to exit successfully with no diffs.

2. Run the targeted Clippy check:
   `cargo clippy`
   - Expect the command to exit successfully.

3. Run the full test suite:
   `cargo test`
   - Expect the command to exit successfully.

4. Run the build check:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
