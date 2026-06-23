# Ticket: Fix the Adw manage-dialog content attachment

Depends on: `tickets/11a-akh-connection-action-bar.md`

## Summary

The Blueprint-backed manage-connections dialog currently aborts at runtime when the window is shown because the code attaches the content widget to `adw::Window` using the GTK child API. `AdwWindow` requires its content to be set with the Adw content property API instead.

This ticket fixes the window attachment so the manage-connections shell can open without the Adwaita runtime error.

## Current Behavior

`src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs` creates an `adw::Window` and then calls `window.set_child(Some(&content))`. At runtime, libadwaita aborts with:

- `gtk_window_set_child() is not supported for AdwWindow`

## Desired Behavior

Update the manage-dialog shell so that:

- the `AkhManageConnectionDialog` window attaches its content with `adw::Window::set_content(...)`
- the window no longer triggers the Adwaita runtime abort when opened
- the existing Blueprint content widget remains unchanged
- the dialog test continues to instantiate the window successfully and now confirms the Adw content is present

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  1. Replace `window.set_child(Some(&content));` with `window.set_content(Some(&content));`.
  2. Keep the existing `AkhManageConnectionDialogContent` widget unchanged.
  3. Update the manage-dialog unit test to assert that the window content is attached after construction.

### Types, Classes, and Functions

#### Update

- `AkhManageConnectionDialog::new` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: function
  - Current signature: `pub(crate) fn new(parent: &gtk::Window, connection_profiles: &[ConnectionProfile], next_connection_id: u64, selected_connection_id: Option<u64>) -> Self`
  - New signature: unchanged
  - Required changes:
    1. Attach the dialog content with `set_content(...)` instead of `set_child(...)`.
    2. Preserve the current window title, size, transient parent, and escape-to-close behavior.
    3. Do not change the dialog content widget tree or its selection/action wiring.
  - Behavior to preserve:
    - the manage dialog still opens with the same split-view content
    - the sidebar and summary pane still render as before

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Existing test name: `constructs_manage_dialog_with_split_view_sidebar_and_content_area`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Add an assertion that `dialog.window().content()` returns `Some(...)` after construction.
    2. Keep the existing title, split-view, sidebar, and action wiring assertions unchanged.
    3. Keep the `emit_clicked()` checks that prove the dialog still wires its callbacks.
  - Expect:
    - the window has Adw content attached
    - the dialog instantiates without triggering the Adwaita runtime abort
  - Existing behavior to preserve:
    - the manage dialog still constructs in a GTK unit test

## Implementation Instructions

1. In `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`, change the manage-dialog window attachment from `set_child(...)` to `set_content(...)`.
2. Update the existing manage-dialog test so it verifies the Adw content is attached after construction.
3. Leave the rest of the manage-dialog shell unchanged.

## Acceptance Criteria

- [x] `AkhManageConnectionDialog::new` uses `adw::Window::set_content(...)`.
- [x] Opening the manage-connections window no longer aborts with `gtk_window_set_child() is not supported for AdwWindow`.
- [x] The manage-dialog unit test confirms the window has attached content.

## Out of Scope

- Do not change the sidebar widget.
- Do not change the connection action bar widget.
- Do not change the dialog action wiring.
- Do not redesign the window shell or switch away from Adw.

# Verification

Run these checks after implementing this ticket:

1. Run the focused manage-dialog test:
   `cargo test manage_connections::manage_connection_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

3. Manually open the manage-connections window in the app:
   - Start the application and open the connection manager window.
   - Expect the window to open without the Adwaita abort.
   - Expect no `gtk_window_set_child() is not supported for AdwWindow` error in stderr.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
