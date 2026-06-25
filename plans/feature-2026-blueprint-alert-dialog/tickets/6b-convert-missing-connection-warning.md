# Ticket: Convert the missing-connection warning to the alert dialog

Depends on: `tickets/5c-alert-dialog-escape-keypress-disabled.md`

## Summary

Replace the inline missing-connection warning window with the reusable `AkhAlertDialog`. The open-report flow should keep the same warning text and the same cancel/continue actions, but the dialog shell and footer should come from the shared alert component.

This ticket only covers the missing-connection warning shown when opening a report.

## Current Behavior

`show_missing_connection_warning_dialog(...)` in `src/app.rs` still creates a custom `gtk::Window` with a manual warning message, a `Cancel` button, and a `Load Report` button.

## Desired Behavior

`show_missing_connection_warning_dialog(...)` must use `AkhAlertDialog` instead of a custom `gtk::Window`.

The dialog must:

- keep the title `Open Report`
- show the message `Query "{query_name}" was created to use connection "{connection_name}". That connection is not available. Do you still want to load the report?`
- use `Cancel` as the cancel label
- use `Load Report` as the primary label
- keep the cancel callback behavior unchanged
- keep the continue/load callback behavior unchanged
- close on cancel and continue/load
- remain modal relative to the supplied parent window

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Replace the custom `gtk::Window` construction in `show_missing_connection_warning_dialog(...)` with `AkhAlertDialog`.
  2. Keep the current warning copy and load-report callback behavior unchanged.
  3. Remove any now-unused inline footer/button construction code from the helper.

### Types, Classes, and Functions

#### Update

- `show_missing_connection_warning_dialog(...)` in `src/app.rs`
  - Kind: function
  - Current signature: `fn show_missing_connection_warning_dialog(parent: &gtk::ApplicationWindow, query_name: &str, connection_name: &str, path: PathBuf, report_definition: ReportDefinition, input_sender: relm4::Sender<AppInput>)`
  - New signature: unchanged
  - Required changes:
    1. Replace the custom GTK window body with `AkhAlertDialog`.
    2. Set the dialog title, message, and button labels to match the existing missing-connection warning.
    3. Wire the primary callback to the existing load-report behavior.
  - Behavior to preserve:
    - The dialog remains modal relative to the report window.
    - Cancel still closes without loading the report.
    - Load Report still continues the open-report flow only after confirmation.

### Tests

#### Create

- Test file: `src/app.rs`
  - Test name: `show_missing_connection_warning_dialog_uses_akh_alert_dialog`
  - Test type: unit
  - Setup:
    - Build the missing-connection warning dialog for sample query and connection names.
  - Action:
    - Inspect the returned `AkhAlertDialog`.
  - Expect:
    - The title is `Open Report`.
    - The message matches the current warning copy.
    - The cancel label is `Cancel`.
    - The primary label is `Load Report`.
    - No secondary button is required.
  - Mocks/fixtures:
    - Sample query and connection names.
  - Existing behavior to preserve:
    - The primary callback still triggers the report load flow.

## Implementation Instructions

1. Replace the inline window creation in `show_missing_connection_warning_dialog(...)` with `AkhAlertDialog`.
2. Use `with_title`, `with_message`, `with_cancel_button`, and `with_primary_button` to preserve the existing behavior.
3. Keep this dialog simple; do not add extra controls or custom body widgets.
4. Add a focused unit test that verifies the alert dialog configuration.

## Acceptance Criteria

- [x] The missing-connection dialog uses `AkhAlertDialog`.
- [x] The warning copy and primary action text stay the same.
- [x] The unit test verifies the alert dialog configuration.

## Out of Scope

- Do not change the report-open flow beyond the dialog shell.
- Do not alter the warning text.
- Do not add custom body widgets to this dialog.
- Do not modify any other report-open dialogs.

# Verification

Run these checks after implementing this ticket:

1. Run the app test slice:
   `cargo test app::tests -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
