# Ticket: Wire the manage-connection actions into the Blueprint shell

Depends on: `tickets/10a-akh-manage-connection-dialog.md`

## Summary

Move the current manage-connections action wiring out of `src/ui/manage_connections.rs` and into the reusable `AkhManageConnectionDialog` shell. This ticket wires the import, add, edit, clone, delete, and export actions into the Blueprint-backed shell and replaces the imperative `show_manage_connections_window` implementation.

## Current Behavior

`src/ui/manage_connections.rs` still owns the full action flow for import, add, edit, clone, delete, export, and refresh. The current manage window is still built and refreshed imperatively.

## Desired Behavior

Update the manage-connections flow so that:

- the Blueprint-backed manage shell owns the action wiring
- the sidebar buttons open the import and add flows
- the content-area buttons open the edit, clone, delete, and export flows
- the current selection and refresh behavior remains unchanged
- `show_manage_connections_window` instantiates the Blueprint-backed manage shell instead of building the window imperatively

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  1. Add the import/add/edit/clone/delete/export callback wiring to the manage shell.
  2. Wire the shell to refresh the selection and content area when the profile list changes.
  3. Keep the split-view layout from the previous ticket unchanged.

- `src/ui/manage_connections.rs`
  1. Replace `show_manage_connections_window` with a call to `AkhManageConnectionDialog`.
  2. Remove the imperative manage-window construction and refresh logic after the new shell is wired.
  3. Keep the underlying persistence helpers and import/export helpers unchanged.

### Types, Classes, and Functions

#### Update

- `show_manage_connections_window` in `src/ui/manage_connections.rs`
  - Kind: function
  - Current signature: `pub(crate) fn show_manage_connections_window(...)`
  - New signature: unchanged
  - Required changes:
    1. Instantiate `AkhManageConnectionDialog`.
    2. Forward the current connection-profile state, next-id counter, and change callback into the shell.
    3. Remove the old imperative `gtk::Window` + `gtk::Paned` UI construction.
  - Behavior to preserve:
    - the manage window still opens with the same data
    - the existing actions still work the same way

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Existing test name: `constructs_manage_dialog_with_split_view_sidebar_and_content_area`
  - New test name: `constructs_manage_dialog_with_split_view_sidebar_content_and_actions`
  - Test type: unit
  - Required changes:
    1. Add assertions for the import and add buttons.
    2. Add assertions for the edit, clone, delete, and export actions being wired.
    3. Keep the split-view and selection assertions from the previous ticket.
  - Expect:
    - the dialog still contains the split-view shell
    - the action callbacks are wired through the shell
  - Existing behavior to preserve:
    - the dialog can still be instantiated in a GTK unit test

## Implementation Instructions

1. Wire the current manage-connections actions into the Blueprint shell.
2. Replace the imperative window construction in `show_manage_connections_window`.
3. Preserve the current persistence and action behavior exactly.

## Acceptance Criteria

- [ ] `show_manage_connections_window` instantiates `AkhManageConnectionDialog`.
- [ ] The manage shell wires the import, add, edit, clone, delete, and export actions.
- [ ] The current selection and refresh behavior still works.
- [ ] The manage dialog tests cover the action wiring.

## Out of Scope

- Do not change the edit or create dialog shells.
- Do not change the connection editor widgets.
- Do not extract the shared action bar helper yet.
- Do not change the schema editor widget.

# Verification

Run these checks after implementing this ticket:

1. Run the focused manage-dialog tests:
   `cargo test manage_connections::manage_connection_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
