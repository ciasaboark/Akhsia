# Ticket: Add a shared opaque error-dialog background helper

Depends on: `tickets/4a-fix-mixed-connection-execution-and-opaque-error-card.md`, `tickets/4b-mark-completed-query-rows-as-succeeded.md`, `tickets/4c-update-batch-progress-status-text.md`

## Summary

The batch execution overlay is already using a solid opaque background, but the plain error dialogs used by query/report execution still inherit the default window styling. That leaves some error popups visually inconsistent with the rest of the execution UI and can allow underlying content to show through.

This ticket introduces one shared styling helper for simple error dialogs and applies it to the query-related error popups that are opened from the report execution and query editor paths.

## Current Behavior

The report-open/save/export error dialog in `src/app.rs` and the query-list error dialog in `src/ui/report_editor/query_tab.rs` both build a plain `gtk::Window` with a `gtk::Box` root, but neither dialog applies a shared opaque background class or CSS rule. Those dialogs can therefore inherit the theme's default surface treatment instead of an explicit solid background.

## Desired Behavior

After this ticket lands:

- A shared helper module must provide one reusable CSS class name and one reusable installer for opaque error-dialog styling.
- The helper must add a solid opaque background color to error-dialog roots instead of relying on default transparent window content.
- `show_error_dialog(...)` in `src/app.rs` must apply the helper to its root container.
- `show_query_error_dialog(...)` in `src/ui/report_editor/query_tab.rs` must apply the helper to its root container.
- The dialog layouts, button behavior, titles, and messages must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/ui/error_dialog.rs`
  1. Create a shared error-dialog styling helper with one exported CSS class constant and one exported installer function.
  2. The installer must load a CSS rule that gives the shared class an opaque solid background color.
  3. The helper must not change dialog layout or behavior.

- `src/ui/mod.rs`
  1. Declare the new `error_dialog` module.
  2. Re-export the shared helper items so other UI modules can apply the same error-dialog styling.
  3. Leave the rest of the module surface unchanged.

- `src/app.rs`
  1. Update `show_error_dialog(...)` so its root container adds the shared error-dialog CSS class.
  2. Call the shared installer before presenting the dialog.
  3. Keep the existing title, message text, and OK-button behavior unchanged.

- `src/ui/report_editor/query_tab.rs`
  1. Update `show_query_error_dialog(...)` so its root container adds the shared error-dialog CSS class.
  2. Call the shared installer before presenting the dialog.
  3. Keep the existing title, message text, and OK-button behavior unchanged.

### Types, Classes, and Functions

#### Create

- `ERROR_DIALOG_STYLE_CLASS` in `src/ui/error_dialog.rs`
  - Kind: constant
  - Signature: `pub(crate) const ERROR_DIALOG_STYLE_CLASS: &str`
  - Visibility/export: exported within the crate
  - Behavior:
    - Holds the CSS class name used by shared error-dialog roots.
    - Must be the single class name used by the helper and call sites.

- `install_error_dialog_css(...)` in `src/ui/error_dialog.rs`
  - Kind: function
  - Signature: `pub(crate) fn install_error_dialog_css(display: &gtk::gdk::Display)`
  - Visibility/export: exported within the crate
  - Inputs:
    - `display`: the GTK display that owns the application window chrome
  - Output/return value:
    - None
  - Behavior:
    - Install a CSS provider once per process or display, using the shared error-dialog class.
    - Set the shared error-dialog background to an opaque solid color.
    - Must not alter any dialog's widget tree or signal wiring.
  - Errors/exceptions:
    - Must not throw

#### Update

- `show_error_dialog(...)` in `src/app.rs`
  - Kind: function
  - Current signature: `fn show_error_dialog(parent: &gtk::ApplicationWindow, title: &str, message: &str)`
  - New signature: unchanged
  - Required changes:
    1. Add the shared error-dialog CSS class to the root box.
    2. Call `install_error_dialog_css(&parent.display())` before `present()`.
    3. Preserve the existing message layout and OK-button behavior.

- `show_query_error_dialog(...)` in `src/ui/report_editor/query_tab.rs`
  - Kind: function
  - Current signature: `fn show_query_error_dialog(parent: &gtk::Window, title: &str, message: &str)`
  - New signature: unchanged
  - Required changes:
    1. Add the shared error-dialog CSS class to the root box.
    2. Call `install_error_dialog_css(&parent.display())` before `present()`.
    3. Preserve the existing message layout and OK-button behavior.

### Tests

None. This ticket only changes styling and shared helper wiring. Verification is covered by the manual UI steps in `# Verification`.

## Implementation Instructions

1. Create a shared error-dialog styling helper in `src/ui/error_dialog.rs`.
2. Expose the helper through `src/ui/mod.rs` so `src/app.rs` and `src/ui/report_editor/query_tab.rs` can use it.
3. Update both error-dialog builders to add the shared CSS class to their root containers and install the shared CSS before presenting the window.
4. Do not change the dialog content, actions, or titles.
5. Keep the change limited to error-dialog styling only.

## Acceptance Criteria

- [x] The report-open/save/export error dialog uses a solid opaque background.
- [x] The query-list error dialog uses a solid opaque background.
- [x] The dialog layouts and buttons remain unchanged.

## Out of Scope

- Do not change manage-connections error dialogs in this ticket.
- Do not change About-window error dialogs in this ticket.
- Do not redesign the dialog layouts.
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
   - Trigger one of the report/app error dialogs that uses `show_error_dialog(...)`.
   - Trigger a query-list error dialog from the report editor.
   - Confirm each dialog has a solid opaque background and no content bleeding through from the window beneath it.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
