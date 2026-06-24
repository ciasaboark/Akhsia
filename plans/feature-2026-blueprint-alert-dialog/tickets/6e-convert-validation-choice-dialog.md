# Ticket: Convert the validation choice dialog to the alert dialog

Depends on: `tickets/5c-alert-dialog-escape-keypress-disabled.md`

## Summary

Replace the inline SQL validation choice window with the reusable `AkhAlertDialog`. The report editor should keep the same warning copy and the same fix/continue actions, but the dialog shell and footer should come from the shared alert component.

This ticket only covers the validation choice shown when report SQL fails validation.

## Current Behavior

`show_validation_choice_dialog(...)` in `src/ui/new_report_dialog.rs` still creates a custom `gtk::Window` with a warning message, a `Cancel` button, a `Continue Anyway` button, and a `Fix Errors` button.

## Desired Behavior

`show_validation_choice_dialog(...)` must use `AkhAlertDialog` instead of a custom `gtk::Window`.

The dialog must:

- keep the title `SQL Validation Error`
- show the warning text generated from the validation error and action label
- use `Fix Errors` as the primary label
- use `Continue Anyway` as the sole secondary button
- remove the cancel button entirely
- keep the fix-errors callback behavior unchanged
- keep the continue-anyway callback behavior unchanged
- close on fix errors and continue anyway
- remain modal relative to the supplied parent window

## Implementation Inventory

### Files to Change

- `src/ui/new_report_dialog.rs`
  1. Replace the custom `gtk::Window` construction in `show_validation_choice_dialog(...)` with `AkhAlertDialog`.
  2. Keep the current warning copy and validation callback behavior unchanged.
  3. Remove any now-unused inline footer/button construction code from the helper.

### Types, Classes, and Functions

#### Update

- `show_validation_choice_dialog(...)` in `src/ui/new_report_dialog.rs`
  - Kind: function
  - Current signature: `fn show_validation_choice_dialog(parent: &gtk::Window, draft: NewReportDraft, validation_error: ValidationError, editor_buffer: &sourceview5::Buffer, editor_view: &sourceview5::View, mode: &ReportDialogMode, close_allowed: Rc<Cell<bool>>)`
  - New signature: unchanged
  - Required changes:
    1. Replace the custom GTK window body with `AkhAlertDialog`.
    2. Set the dialog title, message, and button labels to match the existing validation warning.
    3. Wire the primary callback to the existing fix-errors behavior and the secondary callback to the existing continue-anyway behavior.
    4. Remove the cancel button entirely from the dialog.
  - Behavior to preserve:
    - The dialog remains modal relative to the report editor.
    - Fix Errors still jumps to the validation span and closes the dialog.
    - Continue Anyway still accepts the draft and closes the dialog.

### Tests

#### Create

- Test file: `src/ui/new_report_dialog.rs`
  - Test name: `show_validation_choice_dialog_uses_akh_alert_dialog`
  - Test type: unit
  - Setup:
    - Build the validation-choice dialog for a sample validation error and report mode.
  - Action:
    - Inspect the returned `AkhAlertDialog`.
  - Expect:
    - The title is `SQL Validation Error`.
    - The message matches the current validation warning copy.
    - The primary label is `Fix Errors`.
    - The secondary button label is `Continue Anyway`.
    - The cancel button is absent.
  - Mocks/fixtures:
    - A sample `ValidationError` and minimal report draft state.
  - Existing behavior to preserve:
    - The fix-errors and continue-anyway callbacks still trigger the same validation decisions.

## Implementation Instructions

1. Replace the inline window creation in `show_validation_choice_dialog(...)` with `AkhAlertDialog`.
2. Use `with_title`, `with_message`, `with_primary_button`, and one `add_secondary_button(...)` call to preserve the existing behavior.
3. Do not add a cancel button to the alert dialog.
4. Keep this dialog simple; do not add extra controls or custom body widgets.
5. Add a focused unit test that verifies the alert dialog configuration.

## Acceptance Criteria

- [x] The validation choice dialog uses `AkhAlertDialog`.
- [x] The warning copy and action labels stay the same.
- [x] The cancel button is removed.
- [x] The unit test verifies the alert dialog configuration.

## Out of Scope

- Do not change SQL validation behavior.
- Do not alter the validation error text helper.
- Do not add custom body widgets to this dialog.
- Do not modify unrelated report-editor dialogs.

# Verification

Run these checks after implementing this ticket:

1. Run the report-dialog unit tests:
   `cargo test new_report_dialog::tests -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
