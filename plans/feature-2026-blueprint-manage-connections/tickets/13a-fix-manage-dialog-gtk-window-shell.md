# Ticket: Replace the manage-dialog Adw toplevel with a GTK window

Depends on: `tickets/12a-fix-adwwindow-content-attachment.md`

## Summary

The manage-connections window currently uses `adw::Window` for the toplevel shell. That keeps the Blueprint split-view content working, but it also makes the window chrome behavior depend on libadwaita instead of the platform GTK window shell. For this application, the manage-connections window should use a plain GTK toplevel window so the host OS can provide the standard window controls while the Blueprint content remains inside the client area.

This ticket converts only the manage-dialog shell from `adw::Window` to `gtk::Window`. The Blueprint sidebar, split view, and content widgets must remain unchanged.

## Current Behavior

`src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs` creates the manage dialog with `adw::Window::builder()` and stores the shell as `adw::Window`. The shell uses libadwaita-specific window plumbing even though the dialog content itself is just a GTK/Blueprint widget tree. The current setup does not guarantee native platform window controls for the manage dialog shell.

## Desired Behavior

Update the manage-dialog shell so that:

- the manage-dialog toplevel is a `gtk::Window`
- the Blueprint content widget is still attached as the window child
- the split-view sidebar and content pane continue to render exactly as before
- the dialog still closes on Escape
- the existing manage-dialog unit test verifies the window is a GTK toplevel and still has the expected content attached
- the window continues to use the existing title, default size, application association, and transient parent behavior

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  1. Replace the `adw::Window` field on `AkhManageConnectionDialog` with `gtk::Window`.
  2. Change `AkhManageConnectionDialog::new` to build the shell with `gtk::Window::builder()` and attach the Blueprint content with `set_child(Some(&content))`.
  3. Update any helper signatures that currently accept `&adw::Window`, including the Escape-to-close helper, so they accept `&gtk::Window` instead.
  4. Update the manage-dialog unit test to assert that the window is a GTK toplevel, still has no custom titlebar, and still contains the Blueprint content widget after construction.

### Types, Classes, and Functions

#### Update

- `AkhManageConnectionDialog` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: struct
  - Current fields: `window: adw::Window`, `content: AkhManageConnectionDialogContent`
  - New fields: `window: gtk::Window`, `content: AkhManageConnectionDialogContent`
  - Required changes:
    1. Store a GTK toplevel window instead of an Adw toplevel window.
    2. Preserve the existing content widget field unchanged.
    3. Preserve the current constructor and accessor behavior, but return GTK window references instead of Adw window references.
  - Behavior to preserve:
    - the manage dialog still opens with the same split-view layout
    - the sidebar and content pane still use the same Blueprint widgets

- `AkhManageConnectionDialog::new` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: function
  - Current signature: `pub(crate) fn new(parent: &gtk::Window, connection_profiles: &[ConnectionProfile], next_connection_id: u64, selected_connection_id: Option<u64>) -> Self`
  - New signature: unchanged
  - Required changes:
    1. Build the dialog shell with `gtk::Window::builder()` instead of `adw::Window::builder()`.
    2. Attach the Blueprint content with `window.set_child(Some(&content));`.
    3. Keep the current title, default size, application, and transient parent settings unchanged.
  - Behavior to preserve:
    - the window still receives Escape-to-close handling
    - the dialog content tree still renders the sidebar and connection summary panes

- `install_escape_to_close` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: function
  - Current signature: `fn install_escape_to_close(window: &adw::Window)`
  - New signature: `fn install_escape_to_close(window: &gtk::Window)`
  - Required changes:
    1. Keep the same Escape key controller behavior.
    2. Keep the same `close()` action when Escape is pressed.
    3. Do not change any other dialog behavior.
  - Behavior to preserve:
    - Escape closes the manage-dialog window

- `AkhManageConnectionDialog::window` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: function
  - Current signature: `pub(crate) fn window(&self) -> &adw::Window`
  - New signature: `pub(crate) fn window(&self) -> &gtk::Window`
  - Required changes:
    1. Return the GTK toplevel window reference.
    2. Preserve the method name so existing call sites do not need to change.
    3. Preserve test access to the window object.
  - Behavior to preserve:
    - callers can still inspect and present the manage dialog window

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Existing test name: `constructs_manage_dialog_with_split_view_sidebar_and_content_area`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that `dialog.window()` is a GTK window and not an Adw toplevel.
    2. Keep the existing title, split-view, sidebar, and action wiring assertions unchanged.
    3. Assert that `dialog.window().child().is_some()` so the Blueprint content attachment is verified through the GTK child API.
  - Expect:
    - the manage dialog still constructs successfully
    - the window uses the GTK toplevel API
    - the content widget remains attached inside the window
  - Existing behavior to preserve:
    - the sidebar and content pane still render the selected connection summary

## Implementation Instructions

1. In `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`, replace the `adw::Window` toplevel with `gtk::Window`.
2. Keep the Blueprint content widget and the split-view layout unchanged.
3. Update the Escape-to-close helper and any window accessors so they use GTK window types.
4. Update the existing manage-dialog unit test so it confirms the GTK window shell is present and still contains the Blueprint content.
5. Do not change the Blueprint widget hierarchy or the sidebar/content action wiring in this ticket.

## Acceptance Criteria

- [x] `AkhManageConnectionDialog` uses `gtk::Window` instead of `adw::Window`.
- [x] The manage dialog still opens with the same Blueprint split-view content.
- [x] The window has native GTK toplevel behavior instead of an Adw-managed toplevel.
- [x] The manage-dialog test proves the GTK window still has its Blueprint child attached.
- [x] Escape still closes the manage-dialog window.

## Out of Scope

- Do not change the Blueprint split-view content widget.
- Do not change the sidebar widget.
- Do not change the connection action bar widget.
- Do not change the dialog action wiring.
- Do not change the title, default size, or transient parent behavior.
- Do not remove or alter the app-wide `GTK_CSD` setting in `src/main.rs`.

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
   - Expect the window to show the host OS window controls.
   - Expect the Blueprint split-view content to render as before.
   - Expect no Adwaita runtime abort.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
