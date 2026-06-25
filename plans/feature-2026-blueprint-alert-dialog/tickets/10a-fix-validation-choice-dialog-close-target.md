# Ticket: Close the report editor from the validation-choice dialog

Depends on: None

## Summary

The reusable alert dialog conversion for the SQL validation choice prompt regressed the close behavior. When the user clicks `Continue Anyway`, the callback currently closes `parent.transient_for()` instead of closing the report-editor dialog that triggered the warning.

Fix the callback so the validation-choice prompt still accepts the draft and then closes the report-editor window itself. The report-editor close guard must still be respected, and the behavior should remain limited to the validation-choice path in `src/ui/new_report_dialog.rs`.

## Current Behavior

In `src/ui/new_report_dialog.rs`, `show_validation_choice_dialog()` now uses `AkhAlertDialog`, but the `Continue Anyway` callback still performs this logic:

```rust
if let Some(p) = parent.transient_for() {
    close_allowed.set(true);
    p.close();
}
```

At that point, `parent` is already the report-editor dialog window. Calling `transient_for()` reaches the application window above it, so the callback closes the wrong window hierarchy.

## Desired Behavior

When the user clicks `Continue Anyway`:

1. The dialog must still call `accept_dialog_draft(&mode, draft.clone())`.
2. The dialog must set `close_allowed` to `true` before closing the report-editor dialog.
3. The report-editor dialog window passed into `show_validation_choice_dialog()` must be closed directly.
4. The application window above the editor must remain open.
5. The `Fix Errors` and `Cancel` flows must continue to leave the report-editor dialog open.

## Implementation Inventory

### Files to Change

- `src/ui/new_report_dialog.rs`
  1. Update `show_validation_choice_dialog()` so the `Continue Anyway` callback closes the report-editor dialog itself instead of calling `parent.transient_for()`.
  2. Preserve the existing `accept_dialog_draft(&mode, draft.clone())` call.
  3. Preserve the existing `close_allowed` guard behavior so the report-editor close-request logic still sees the approved state before the window closes.

- `plans/feature-2026-blueprint-alert-dialog/README.md`
  1. Mark this ticket complete only after the implementation and verification pass.

### Types, Classes, and Functions

#### Update

- `show_validation_choice_dialog()` in `src/ui/new_report_dialog.rs`
  - Kind: function
  - Current signature: `fn show_validation_choice_dialog(parent: &gtk::Window, draft: NewReportDraft, validation_error: ValidationError, editor_buffer: &sourceview5::Buffer, editor_view: &sourceview5::View, mode: &ReportDialogMode, close_allowed: Rc<Cell<bool>>)`
  - New signature: unchanged
  - Required changes:
    1. Capture the report-editor window directly so the `Continue Anyway` callback can close it.
    2. Remove the `parent.transient_for()` lookup from the `Continue Anyway` callback.
    3. Keep the validation-error rendering and `accept_dialog_draft` behavior unchanged.
  - Behavior to preserve:
    - The `Fix Errors` button still reveals the validation span and returns focus to the SQL editor.
    - The alert dialog still uses the reusable Blueprint shell and remains modal.

### Tests

#### Update

- Test file: `src/ui/new_report_dialog.rs`
  - Existing test name: locate the existing validation-choice dialog tests in the module and add coverage near them.
  - New test name: unchanged for existing tests; add one new regression test.
  - Test type: unit
  - Required changes:
    1. Add a regression test that verifies the `Continue Anyway` action closes the report-editor dialog itself rather than the application window above it.
    2. Set up a parent window chain that makes the transient relationship observable.
    3. Assert that the correct window is closed after the callback runs.
  - Expect:
    - The report-editor dialog closes.
    - The parent application window remains open.
  - Existing behavior to preserve:
    - Existing validation-choice behavior and other report editor dialog tests continue to pass.

## Implementation Instructions

1. Edit `src/ui/new_report_dialog.rs` only within `show_validation_choice_dialog()` and its directly related tests.
2. Do not change the reusable alert dialog wrapper for this ticket.
3. Do not change unrelated dialog flows in `src/app.rs`, `src/ui/manage_connections.rs`, or `src/ui/report_editor/query_tab.rs`.
4. Ensure the `Continue Anyway` callback closes the actual report-editor window that owns the validation prompt.
5. Add a focused regression test that fails if the wrong transient parent is closed.

## Acceptance Criteria

- [ ] Clicking `Continue Anyway` in the SQL validation choice dialog closes the report-editor dialog window.
- [ ] The application window above the editor remains open after `Continue Anyway`.
- [ ] Clicking `Fix Errors` still reveals the validation span and leaves the editor open.
- [ ] Existing report-editor tests continue to pass.

## Out of Scope

- Do not change the reusable alert dialog implementation.
- Do not redesign the validation-choice dialog body.
- Do not change the report validation rules.
- Do not alter unrelated dialogs or windows.
- Do not remove or weaken existing tests unrelated to this flow.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted report-editor tests.
   `cargo test ui::new_report_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the full unit suite.
   `cargo test`
   - Expect the command to exit successfully.

3. Run the project build.
   `cargo build`
   - Expect the command to exit successfully.

4. Manually verify the validation-choice flow in the app.
   - Open the report editor.
   - Enter SQL that produces a non-blocking validation warning.
   - Click `Continue Anyway`.
   - Confirm the report-editor dialog closes and the application window remains open.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
