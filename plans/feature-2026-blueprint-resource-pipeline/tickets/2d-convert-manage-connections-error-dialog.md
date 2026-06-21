# Ticket: Convert the manage-connections error dialog to AkhErrorDialog

Depends on: `tickets/2c-convert-about-and-app-error-dialogs.md`

## Summary

Route the remaining single-button error dialog in `src/ui/manage_connections.rs` through the reusable `AkhErrorDialog` wrapper. This dialog already fits the shared Blueprint-backed error-dialog shape: one short message, no subtitle requirement, and a single confirmation button.

This ticket does not change the manage-connections window itself or any of the connection editor flows.

## Current Behavior

`show_error_dialog(...)` in `src/ui/manage_connections.rs` still builds its own GTK window, body label, spacer, separator, and `OK` button manually.

The helper is used for import/export failures in the manage-connections flow, so it is a good fit for the reusable `AkhErrorDialog` window wrapper.

## Desired Behavior

Update the helper so it constructs and presents `AkhErrorDialog` instead of building a bespoke window tree.

Required behavior:

- keep the supplied title as the window title
- keep the supplied message text unchanged
- keep the confirmation button label as `OK`
- keep the dialog modal relative to its parent window
- keep the dialog closing when the confirmation button is clicked

Do not change any other dialogs in this ticket.

## Implementation Inventory

### Files to Change

- `src/ui/manage_connections.rs`
  1. Replace the manual `gtk::Window::builder()` error dialog with `AkhErrorDialog`.
  2. Keep the supplied title and message unchanged.
  3. Preserve the existing modal-parent behavior and keep the confirmation button label `OK`.

### Types, Classes, and Functions

#### Update

- `show_error_dialog` in `src/ui/manage_connections.rs`
  - Kind: function
  - Current signature: `fn show_error_dialog(parent: &gtk::Window, title: &str, message: &str)`
  - New signature: unchanged
  - Required changes:
    1. Build and present `AkhErrorDialog` instead of manually assembling the window.
    2. Keep the title and message values unchanged.
    3. Keep the confirmation button label `OK`.
  - Behavior to preserve:
    - the manage-connections error dialog stays modal for its parent
    - the dialog still closes when the user clicks the confirmation button

### Tests

None. No automated test is required for this ticket because the helper is a narrow wiring change that is covered by the existing app-level dialog tests and manual runtime verification.

## Implementation Instructions

1. Replace the hand-built GTK window in `show_error_dialog(...)` with the reusable `AkhErrorDialog`.
2. Keep the existing parent-modal presentation behavior.
3. Preserve the current confirmation button label.
4. Do not modify any of the manage-connections editor flows outside this helper.

## Acceptance Criteria

- [ ] `show_error_dialog(...)` in `src/ui/manage_connections.rs` uses `AkhErrorDialog` instead of building its own GTK window.
- [ ] `show_error_dialog(...)` in `src/ui/manage_connections.rs` still shows a single `OK` button and keeps the same title and message text.
- [ ] The dialog remains modal relative to its parent window.

## Out of Scope

- Do not change the manage-connections window itself.
- Do not convert any other error dialogs in this ticket.
- Do not alter unrelated warning or confirmation windows.
- Do not change the reusable dialog’s layout again unless the manage-connections call site requires a small follow-up fix.

# Verification

Run these checks after implementing this ticket:

1. Run the manage-connections module tests, if any exist:
   `cargo test ui::manage_connections -- --nocapture`
   - Expect the command to exit successfully.

2. Run the app-level tests:
   `cargo test app:: -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
