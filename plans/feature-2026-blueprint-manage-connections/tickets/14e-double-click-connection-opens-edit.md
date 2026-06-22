# Ticket: Open the connection editor when a sidebar row is double-clicked

Depends on: `tickets/13a-fix-manage-dialog-gtk-window-shell.md`

## Summary

Selecting a connection row in the manage-connections sidebar currently only updates the selected connection. Users also need a faster way to launch the editor for that connection directly from the list. Double-clicking a connection row should open the edit dialog for that specific connection without requiring the separate Edit footer button.

This ticket adds the double-click activation path to the sidebar row widget, routes that activation through the sidebar, and connects it to the existing edit action in the manage dialog. No additional disabled-state checks are needed because the edit action is available whenever a connection is selected.

## Current Behavior

`AkhConnectionListRow` only emits the normal click/selection path. `AkhConnectionSidebar` forwards single-click row selection to the manage shell, and `AkhManageConnectionDialog` only opens the editor when the Edit footer button is clicked.

Double-clicking a sidebar row does not currently trigger the edit action.

## Desired Behavior

Update the sidebar interaction so that:

- a single click on a row still selects that connection
- a double-click on a row opens the edit flow for that same connection
- the edit action receives the activated connection profile
- the existing Edit footer button continues to work as before
- no extra enabled/disabled state checks are introduced for the edit action

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  1. Add a double-click activation callback path to the row widget.
  2. Add a `connect_double_clicked` method that lets the sidebar hook the activation behavior.
  3. Add a small test-only helper that triggers the same double-click activation path without needing a real pointer event.

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  1. Add callback storage for row activation events.
  2. Add a `connect_connection_activated` method for the manage shell to wire the edit action.
  3. When rebuilding rows, connect each row's double-click activation to the stored callback with the activated profile id.

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  1. Wire the sidebar activation callback to the existing edit callback by resolving the activated profile id back to its full `ConnectionProfile`.
  2. Keep the single-click selection callback unchanged.
  3. Do not add any extra disabled-state checks for the edit action.

### Types, Classes, and Functions

#### Update

- `AkhConnectionListRow` in `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  - Kind: class
  - Current behavior: emits only the normal click path
  - New behavior: emit a separate double-click activation callback
  - Required changes:
    1. Detect a primary-button double-click on the row.
    2. Route that gesture to the stored double-click callback.
    3. Preserve the existing single-click behavior unchanged.
  - Behavior to preserve:
    - the row still behaves like a normal selectable button on single click

- `AkhConnectionSidebar` in `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Kind: class
  - Required changes:
    1. Store a row-activation callback separately from the existing selection callback.
    2. Connect each row's double-click activation to the row-activation callback.
    3. Pass the activated connection id through unchanged.
  - Behavior to preserve:
    - row selection still updates the sidebar selection state
    - import/add callbacks remain unchanged

- `AkhManageConnectionDialogContent::new` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: function
  - Required changes:
    1. Hook the sidebar row-activation callback to the existing edit callback.
    2. Resolve the activated id to the full connection profile before invoking the edit callback.
    3. Leave the selection callback and footer actions unchanged.
  - Behavior to preserve:
    - clicking the Edit footer button still opens the editor as before

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  - Test name: `forwards_double_click_activation_to_the_row_callback`
  - Test type: unit
  - Setup:
    - create a sample row with a connection profile
    - connect a counter callback to the new double-click activation path
  - Action:
    - invoke the test-only helper that triggers the row's double-click activation path
  - Expect:
    - the activation callback runs exactly once
    - the normal selected styling remains unaffected
  - Mocks/fixtures:
    - a sample `ConnectionProfile`
  - Existing behavior to preserve:
    - the row still supports the existing label and selected-state assertions

#### Update

- Test file: `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Existing test name: `constructs_manage_dialog_with_split_view_sidebar_and_content_area`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Double-click the second sidebar row using the new test-only activation helper.
    2. Assert that the edit callback count increments for the activated connection.
    3. Keep the existing selection and footer button assertions unchanged.
  - Expect:
    - double-clicking a row opens the edit path for that row's profile
  - Existing behavior to preserve:
    - single-click selection still updates the selected connection id

## Implementation Instructions

1. In `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`, add a dedicated double-click activation path that the sidebar can hook.
2. In `src/ui/blueprint/manage_connections/sidebar/mod.rs`, add a row-activation callback and wire each row's double-click to it.
3. In `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`, route the row-activation callback to the existing edit callback using the activated profile.
4. Update the row and manage-dialog tests so they prove that a double-click opens the editor for the clicked connection.
5. Do not add any extra state checks for whether the edit button is enabled.

## Acceptance Criteria

- [ ] Double-clicking a connection row triggers the edit flow for that connection.
- [ ] Single-click row selection still works exactly as before.
- [ ] The Edit footer button still works exactly as before.
- [ ] The new row-activation path is covered by unit tests.

## Out of Scope

- Do not change the row label text.
- Do not change the sidebar header layout.
- Do not change the delete button presentation.
- Do not add extra edit-button enablement checks.
- Do not change the manage-dialog footer ordering.

# Verification

Run these checks after implementing this ticket:

1. Run the focused row/sidebar/manage-dialog tests:
   `cargo test manage_connections::connection_list_row -- --nocapture`
   `cargo test manage_connections::sidebar -- --nocapture`
   `cargo test manage_connections::manage_connection_dialog -- --nocapture`
   - Expect each command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

3. Manually test the manage-connections window:
   - Single-click a row and confirm it only changes selection.
   - Double-click the same row and confirm the edit dialog opens for that connection.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
