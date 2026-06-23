# Ticket: Stop rebuilding sidebar rows when the selected connection changes

Depends on: `tickets/14l-unify-edit-request-events.md`

## Summary

The manage-connections sidebar currently rebuilds all connection rows whenever the selected connection id changes. That destroys the row widget during the first click of a double-click sequence, which prevents the second click from completing on the same widget.

This ticket changes the sidebar so selection updates only toggle selection styling in place. The row list should still rebuild when the underlying connection profiles change, but not when the user merely selects a different row.

## Current Behavior

`AkhConnectionSidebar::set_selected_connection_id(...)` calls `rebuild_connection_rows()`. The row click handler calls `set_selected_connection_id(Some(profile_id))`, which means a single click tears down and recreates the list rows. Because double-click detection depends on the same row widget receiving both clicks, the first click destroys the widget before the second click lands.

## Desired Behavior

The sidebar should keep the current row widgets alive when selection changes:

- clicking a row should update the selected id
- the selected styling should move from the previously selected row to the newly selected row without rebuilding the entire list
- double-clicking a row should continue to work on the same row widget
- the sidebar should still rebuild its rows when the profile list itself changes, such as after add, delete, or import

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  1. Change `set_selected_connection_id(...)` so it no longer calls `rebuild_connection_rows()` for selection-only changes.
  2. Add an in-place helper that updates the selected CSS class on the existing row widgets when selection changes.
  3. Keep `rebuild_connection_rows()` for profile-list refreshes only.

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Test updates:
    1. Update the sidebar selection test to assert selection changes do not rebuild the row list.
    2. Add a test that verifies the selected CSS class moves from one existing row to another without recreating the rows.
    3. Keep the row-click and edit-request coverage from the earlier remediation ticket.

### Types, Classes, and Functions

#### Update

- `AkhConnectionSidebar` in `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Kind: class / GTK subclass wrapper
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Stop rebuilding rows on selection-only updates.
    2. Keep the selected id state in sync with the visible rows.
    3. Preserve row selection, edit-request emission, and row creation behavior.

- `set_selected_connection_id(...)` in `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Kind: method
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Update the stored selected id.
    2. Update the selected CSS class in place on the existing row widgets.
    3. Do not clear and rebuild the list box for selection-only changes.

- `rebuild_connection_rows(...)` in `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Kind: method
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Keep rebuilding rows when the profile list changes.
    2. Keep the selected row styling consistent with the current selected id after a rebuild.
    3. Do not use it as the implementation for selection-only updates anymore.

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Existing test name: `resolve_selected_connection_id_prefers_an_existing_profile`
  - New test name: `resolve_selected_connection_id_prefers_an_existing_profile`
  - Test type: unit
  - Required changes:
    1. Keep the selection-resolution coverage unchanged.
    2. Extend the test to confirm the helper still picks the first profile when the selected id is invalid.
    3. Do not change the helper’s behavior.
  - Expect:
    - Selection resolution still prefers a valid selected id and otherwise falls back to the first profile.

- Test file: `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Existing test name: `forwards_double_click_edit_request_to_the_sidebar_callback`
  - New test name: `forwards_double_click_edit_request_to_the_sidebar_callback`
  - Test type: unit
  - Required changes:
    1. Keep the edit-request callback coverage from the previous remediation ticket.
    2. Ensure the test remains valid after the sidebar stops rebuilding rows on selection changes.
    3. Use the existing row widget path to verify the callback still fires.
  - Expect:
    - Double-clicking a sidebar row still emits one edit request after the selection-update change.

#### Create

- Test file: `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Test name: `set_selected_connection_id_updates_row_selection_without_rebuilding_rows`
  - Test type: unit
  - Setup:
    - Construct a sidebar with at least two connection profiles.
    - Capture the first row widget instances before changing selection.
  - Action:
    - Call `set_selected_connection_id(...)` with a different valid profile id.
  - Expect:
    - The original row widgets remain the same instances.
    - The selected CSS class moves to the newly selected row.
    - The sidebar list container does not get cleared and rebuilt for the selection-only update.
  - Mocks/fixtures:
    - Use the existing sample connection profile fixtures in the sidebar test module.
  - Existing behavior to preserve:
    - The sidebar still selects a valid profile id when a valid id is provided.

## Implementation Instructions

1. Keep `rebuild_connection_rows()` as the code path for actual profile-list refreshes.
2. Change `set_selected_connection_id(...)` so it only updates selection state and row styling in place.
3. Add whichever small helper is needed to toggle the selected CSS class on existing rows without destroying them.
4. Verify that the first click of a double-click no longer triggers a row rebuild.
5. Do not alter the edit-request callback, the action bar, or the manage-dialog edit flow in this ticket.

## Acceptance Criteria

- [x] Selecting a different connection does not clear and recreate the sidebar rows.
- [x] The selected row styling moves to the newly selected row without rebuilding the list.
- [x] Double-clicking a sidebar row still emits the edit-request callback after the selection change fix.

## Out of Scope

- Do not change the row double-click callback names.
- Do not change the details footer action bar.
- Do not change the edit dialog, create dialog, or manage dialog edit-session flow.
- Do not change the import/add/delete/clone/export actions.
- Do not change the SQLite or ODBC display widgets.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted sidebar test suite:
   `cargo test manage_connections::sidebar -- --nocapture`
   - Expect the command to exit successfully.

2. Run the targeted manage-dialog test suite:
   `cargo test manage_connections::manage_connection_dialog -- --nocapture`
   - Expect the command to exit successfully.

3. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
