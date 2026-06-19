# Ticket: Apply the shared error-dialog background to manage and about windows

Depends on: `tickets/5a-shared-error-dialog-background-helper.md`

## Summary

The shared opaque error-dialog helper will cover the report/app and query-editor error dialogs first. The remaining generic error dialogs in connection management and the About window should use the same helper so all user-visible error popups share the same solid background treatment.

This ticket finishes the dialog styling cleanup by applying the shared helper to the remaining error-dialog windows.

## Current Behavior

`src/ui/manage_connections.rs` and `src/ui/about_window.rs` each build a simple error dialog with a plain `gtk::Box` root, but neither window applies the shared opaque error-dialog class. Those dialogs can therefore keep the default transparent-looking content surface instead of the solid background used by the batch popup.

## Desired Behavior

After this ticket lands:

- `show_error_dialog(...)` in `src/ui/manage_connections.rs` must apply the shared error-dialog background helper to its root container.
- `show_about_error(...)` in `src/ui/about_window.rs` must apply the shared error-dialog background helper to its root container.
- The dialog layouts, titles, text content, and button behavior must remain unchanged.
- The shared styling from ticket `5a` must be reused instead of adding another one-off CSS rule.

## Implementation Inventory

### Files to Change

- `src/ui/manage_connections.rs`
  1. Import the shared error-dialog helper from `crate::ui`.
  2. Add the shared CSS class to the error dialog root container.
  3. Call the shared installer before presenting the dialog.

- `src/ui/about_window.rs`
  1. Import the shared error-dialog helper from `crate::ui`.
  2. Add the shared CSS class to the error dialog root container.
  3. Call the shared installer before presenting the dialog.

### Types, Classes, and Functions

#### Update

- `show_error_dialog(...)` in `src/ui/manage_connections.rs`
  - Kind: function
  - Current signature: `fn show_error_dialog(parent: &gtk::Window, title: &str, message: &str)`
  - New signature: unchanged
  - Required changes:
    1. Add the shared error-dialog CSS class to the root box.
    2. Call the shared installer before `present()`.
    3. Preserve the existing title, message, and OK-button behavior.

- `show_about_error(...)` in `src/ui/about_window.rs`
  - Kind: function
  - Current signature: `fn show_about_error(parent: &gtk::Window, message: &str)`
  - New signature: unchanged
  - Required changes:
    1. Add the shared error-dialog CSS class to the root box.
    2. Call the shared installer before `present()`.
    3. Preserve the existing title, message, and Close-button behavior.

### Tests

None. This ticket only applies the shared styling helper to the remaining error dialogs. Verification is covered by the manual UI checks in `# Verification`.

## Implementation Instructions

1. Import the helper created by ticket `5a-shared-error-dialog-background-helper.md`.
2. Update the manage-connections error dialog to use the shared opaque background class.
3. Update the About-window error dialog to use the shared opaque background class.
4. Do not alter any dialog copy, layout, or button wiring.
5. Reuse the shared helper from ticket `5a` instead of adding a second CSS rule.

## Acceptance Criteria

- [x] The manage-connections error dialog uses a solid opaque background.
- [x] The About-window error dialog uses a solid opaque background.
- [x] The dialog layouts and actions remain unchanged.

## Out of Scope

- Do not change the report/app error dialog in this ticket.
- Do not change the query-list error dialog in this ticket.
- Do not redesign any dialog layouts.
- Do not change the wording of any error messages.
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
   - Open the Manage Connections window and trigger a connection import/export error.
   - Open the About window and trigger its error path if available.
   - Confirm both dialogs use a solid opaque background and do not show content bleeding through from the windows beneath them.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
