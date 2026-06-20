# Ticket: Convert the About and app error dialogs to AkhErrorDialog

Depends on: `tickets/2b-adjust-akh-error-dialog-layout.md`

## Summary

Route the remaining single-button error dialogs in `src/ui/about_window.rs` and `src/app.rs` through the reusable `AkhErrorDialog` wrapper. These two dialogs already fit the shared Blueprint-backed error-dialog shape: one short message, an optional subtitle, and a single confirmation button.

This ticket does not change the About window itself or any multi-button confirmation dialogs.

## Current Behavior

`show_about_error(...)` in `src/ui/about_window.rs` still builds its own GTK window, body label, and `Close` button manually.

`show_error_dialog(...)` in `src/app.rs` still builds its own GTK window, body label, spacer, separator, and `OK` button manually.

Both dialogs already show a single confirmation button and a single error message, so they can share the same reusable `AkhErrorDialog` window wrapper.

## Desired Behavior

Update both call sites so they construct and present `AkhErrorDialog` instead of building bespoke window trees.

Required behavior:

- `show_about_error(...)` should use:
  - window title: `About Akhsia`
  - subtitle: `About window error`
  - body message: the existing error text
  - confirmation button label: `Close`
- `show_error_dialog(...)` in `src/app.rs` should:
  - keep the supplied title as the window title
  - use the supplied message text unchanged
  - keep the confirmation button label as `OK`
- Both dialogs must still be modal relative to their parent windows.
- The reusable dialog should continue to close when the confirmation button is clicked.

Do not change any other dialogs in this ticket.

## Implementation Inventory

### Files to Change

- `src/ui/about_window.rs`
  1. Replace the manual `gtk::Window::builder()` error dialog with `AkhErrorDialog`.
  2. Set the window title to `About Akhsia`, the subtitle to `About window error`, and the button label to `Close`.
  3. Keep the message text unchanged and preserve the existing modal-parent behavior.

- `src/app.rs`
  1. Replace the manual `gtk::Window::builder()` error dialog with `AkhErrorDialog`.
  2. Keep the supplied title and message unchanged.
  3. Preserve the existing modal-parent behavior and keep the button label `OK`.

### Types, Classes, and Functions

#### Update

- `show_about_error` in `src/ui/about_window.rs`
  - Kind: function
  - Current signature: `fn show_about_error(parent: &gtk::Window, message: &str)`
  - New signature: unchanged
  - Required changes:
    1. Build and present `AkhErrorDialog` instead of manually assembling the window.
    2. Keep the message text unchanged.
    3. Use a single confirmation button labeled `Close`.
  - Behavior to preserve:
    - the About-window error dialog stays modal for its parent
    - the dialog still closes when the user clicks the confirmation button

- `show_error_dialog` in `src/app.rs`
  - Kind: function
  - Current signature: `fn show_error_dialog(parent: &gtk::ApplicationWindow, title: &str, message: &str)`
  - New signature: unchanged
  - Required changes:
    1. Build and present `AkhErrorDialog` instead of manually assembling the window.
    2. Keep the title and message values unchanged.
    3. Keep the confirmation button label `OK`.
  - Behavior to preserve:
    - the app-level error dialog stays modal for its parent
    - the dialog still closes when the user clicks the confirmation button

### Tests

#### Update

- Test file: `src/ui/about_window.rs`
  - Existing test name: `show_about_error_...` if a direct unit test exists for the helper, otherwise locate the existing About-window error test by searching for the helper name.
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert the helper now uses `AkhErrorDialog`.
    2. Assert the window title is `About Akhsia`.
    3. Assert the subtitle is `About window error` and the button label is `Close`.
  - Expect:
    - the About error path uses the shared dialog wrapper
  - Existing behavior to preserve:
    - the dialog remains modal for the parent window

- Test file: `src/app.rs`
  - Existing test name: `show_error_dialog_...` if a direct unit test exists for the helper, otherwise locate the existing app error-dialog test by searching for the helper name.
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert the helper now uses `AkhErrorDialog`.
    2. Assert the supplied title and message are preserved.
    3. Assert the dialog remains modal for the parent window.
  - Expect:
    - the app-level error path uses the shared dialog wrapper
  - Existing behavior to preserve:
    - the button label remains `OK`

## Implementation Instructions

1. Replace the hand-built GTK windows in `show_about_error(...)` and `show_error_dialog(...)` with the reusable `AkhErrorDialog`.
2. Keep the existing parent-modal presentation behavior.
3. Use the About-window subtitle to explain the failing action, but keep the body message text unchanged.
4. Preserve the current confirmation button labels.
5. Update or add the narrowest possible tests that prove the helpers now route through `AkhErrorDialog`.

## Acceptance Criteria

- [x] `show_about_error(...)` uses `AkhErrorDialog` instead of building its own GTK window.
- [x] `show_about_error(...)` still shows a single `Close` button and keeps the same error message text.
- [x] `show_error_dialog(...)` in `src/app.rs` uses `AkhErrorDialog` instead of building its own GTK window.
- [x] `show_error_dialog(...)` in `src/app.rs` still shows a single `OK` button and keeps the same title and message text.
- [x] Both dialogs remain modal relative to their parent windows.

## Out of Scope

- Do not change the About window itself.
- Do not convert any multi-button confirmation dialogs in this ticket.
- Do not convert `src/ui/manage_connections.rs::show_error_dialog(...)` yet.
- Do not change the reusable dialog’s layout again unless the About/app call sites require a small follow-up fix.
- Do not alter unrelated warning or confirmation windows.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted About-window tests:
   `cargo test ui::about_window -- --nocapture`
   - Expect the command to exit successfully.

2. Run the app tests that cover the shared error dialog helper:
   `cargo test app:: -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
