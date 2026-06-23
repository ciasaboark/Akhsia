# Ticket: Unify edit-request events from the sidebar and details footer

Depends on: `tickets/14d-rename-list-action-bar-and-extract-details-actions.md`

## Summary

The manage-connections shell currently exposes two separate edit entry points: double-clicking a connection row in the sidebar and clicking the Edit button in the details footer. Both should emit the same edit-request event so the manage-connections controller handles editing from a single code path.

This ticket renames the edit-related callbacks to make the intent explicit, wires the sidebar and footer to the same edit-request signal, and updates the manage-connections controller to listen for that signal and open the edit dialog from one place.

## Current Behavior

The sidebar emits a callback named `connect_connection_activated(...)` when a row is double-clicked, while the footer emits a separate callback named `connect_edit_clicked(...)` when the Edit button is pressed. The manage-connections controller receives those signals through different method names, which makes the edit flow harder to reason about and makes it easy for one entry point to drift from the other.

## Desired Behavior

Both edit entry points should emit the same request semantics:

- double-clicking a connection row should emit an edit request for that connection profile
- clicking the Edit button in the details footer should emit the same edit request for the currently selected connection profile
- the manage-connections controller should receive that edit request through one explicit method name and continue opening the edit dialog from that single code path
- existing selection behavior, clone/delete/export behavior, and row styling must remain unchanged

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  1. Rename the stored row double-click callback field from `on_connection_activated` to `on_edit_requested`.
  2. Rename the public connection callback method from `connect_connection_activated(...)` to `connect_edit_requested(...)`.
  3. Keep the row double-click wiring unchanged except for forwarding into the renamed edit-request callback.

- `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  1. Rename the stored edit callback field from `on_edit_clicked` to `on_edit_requested`.
  2. Rename the public edit-button callback method from `connect_edit_clicked(...)` to `connect_edit_requested(...)`.
  3. Keep the Edit button itself unchanged; only the callback name and signal wiring should change.

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  1. Rename the manage-dialog edit callback field and forwarding method from `on_edit_clicked` / `connect_edit_clicked(...)` to `on_edit_requested` / `connect_edit_requested(...)`.
  2. Wire both the sidebar row double-click path and the details footer Edit button into the same edit-request callback.
  3. Keep the existing selection, clone, delete, export, and selection-refresh behavior unchanged.

- `src/ui/manage_connections.rs`
  1. Update the manage-connections controller to listen for the renamed edit-request callback.
  2. Keep the existing editor-opening logic, persistence flow, and refresh behavior unchanged.

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Test updates:
    1. Rename the test callback variables and assertions from `activated` / `clicked` terminology to `edit_requested`.
    2. Keep the double-click behavior test coverage, but assert the renamed edit-request callback fires.

- `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  - Test updates:
    1. Rename the edit-button callback test variables and assertions to `edit_requested`.
    2. Keep the button click coverage, but assert the renamed edit-request callback fires.

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Test updates:
    1. Rename the manage-dialog callback variables and assertions to `edit_requested`.
    2. Keep the row double-click and footer Edit button coverage, but assert both paths hit the same edit-request counter.

### Types, Classes, and Functions

#### Update

- `AkhConnectionSidebar` in `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Kind: class / GTK subclass wrapper
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Rename the edit-request callback storage field.
    2. Rename the callback registration method.
    3. Preserve the row selection behavior and the double-click emission behavior.

- `AkhConnectionDetailsActionBar` in `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  - Kind: class / GTK subclass wrapper
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Rename the edit-request callback storage field.
    2. Rename the callback registration method.
    3. Preserve the other action buttons and their callbacks unchanged.

- `AkhManageConnectionDialog` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: class / GTK wrapper
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Rename the edit-request callback storage field and public registration method.
    2. Route both sidebar and footer edit requests into the same callback path.
    3. Preserve all non-edit actions and content refresh behavior unchanged.

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Existing test name: `forwards_double_click_activation_to_the_row_callback`
  - New test name: `forwards_double_click_edit_request_to_the_sidebar_callback`
  - Test type: unit
  - Required changes:
    1. Rename the local counter and callback registration to the edit-request terminology.
    2. Keep the same double-click action.
    3. Assert the edit-request callback fires exactly once.
  - Expect:
    - Double-clicking a sidebar row emits one edit request.

- Test file: `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  - Existing test name: `constructs_connection_details_action_bar_with_export_clone_edit_and_delete_buttons`
  - New test name: `constructs_connection_details_action_bar_with_export_clone_edit_and_delete_buttons`
  - Test type: unit
  - Required changes:
    1. Rename the edit callback counter and registration to the edit-request terminology.
    2. Keep the same Edit button click action.
    3. Assert the edit-request callback fires exactly once.
  - Expect:
    - Clicking the Edit button emits one edit request.

- Test file: `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Existing test name: `constructs_manage_dialog_with_split_view_sidebar_and_content_area`
  - New test name: `constructs_manage_dialog_with_split_view_sidebar_and_content_area`
  - Test type: unit
  - Required changes:
    1. Rename the edit callback counter and registration to the edit-request terminology.
    2. Keep the sidebar double-click and footer Edit button actions.
    3. Assert both actions increment the same edit-request counter.
  - Expect:
    - Either edit entry point produces the same edit-request signal.

## Implementation Instructions

1. Rename the sidebar callback API to edit-request terminology first, then update the connection-details footer callback API to match.
2. Update the manage-dialog wrapper to use the same edit-request name for both widgets.
3. Update `src/ui/manage_connections.rs` to listen for the renamed callback and keep opening the edit dialog there.
4. Update the tests in the same files so they still prove the double-click and Edit button behaviors after the rename.
5. Do not change selection, delete, clone, export, or schema behavior in this ticket.

## Acceptance Criteria

- [x] Double-clicking a connection row emits the same edit-request signal that the Edit button emits.
- [x] The manage-connections controller receives the renamed edit-request callback and still opens the edit dialog from one code path.
- [x] The sidebar, footer, and manage-dialog tests all pass with the renamed edit-request terminology.

## Out of Scope

- Do not change the delete, clone, export, import, or add actions.
- Do not change the row selection behavior.
- Do not change the edit dialog implementation itself.
- Do not move edit-session state into a different widget in this ticket.
- Do not change the SQLite or ODBC connection editor widgets.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted sidebar test suite:
   `cargo test manage_connections::sidebar -- --nocapture`
   - Expect the command to exit successfully.

2. Run the targeted details action bar test suite:
   `cargo test manage_connections::connection_details_action_bar -- --nocapture`
   - Expect the command to exit successfully.

3. Run the targeted manage-dialog test suite:
   `cargo test manage_connections::manage_connection_dialog -- --nocapture`
   - Expect the command to exit successfully.

4. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
