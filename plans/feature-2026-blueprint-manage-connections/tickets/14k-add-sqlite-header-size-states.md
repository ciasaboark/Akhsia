# Ticket: Add database-size header states to the SQLite display and editor

Depends on: `tickets/14j-reuse-sqlite-table-list-widget.md`

## Summary

After the SQLite table list has been extracted and reused, the remaining SQLite polish is to move the database size into the header card in both the read-only display and the editor. The header size value needs to support four states: a plain `-` when no database file is selected, a spinner while the size is being calculated, a formatted size once the calculation completes, and a dangerous `Error` label with a tooltip when calculation fails.

This ticket only adds the header-size state handling and the shared plumbing needed to drive it. It does not change the table list widget itself.

## Current Behavior

The SQLite display and editor show the file size inside the lower metadata section, and they do not expose a shared header-size state. There is no explicit loading, error, or tooltip state for the size value.

## Desired Behavior

Update the SQLite display and editor so that:

- the database size appears in the top header card for both views
- a missing database file shows `-`
- an in-progress calculation shows a spinner
- a successful calculation shows the formatted file size
- a failed calculation shows `Error` in the dangerous text style
- hovering over `Error` shows the full error message in a tooltip
- the lower table list section stays handled by the shared SQLite table list widget from the previous tickets

## Implementation Inventory

### Files to Change

- `src/ui/manage_connections/sqlite.rs`
  1. Add a database-size state model that can represent missing, loading, ready, and error states.
  2. Expose a helper that calculates the SQLite file size without forcing the widget itself to query SQLite.
  3. Keep the table-sampling behavior unchanged.

- `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  1. Move the database-size label into the top summary card.
  2. Add support for the four database-size states and the error tooltip.
  3. Keep the lower table list widget usage unchanged from the previous ticket.

- `src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs`
  1. Move the database-size label into the editor header area.
  2. Add support for the four database-size states and the error tooltip.
  3. Keep the existing editor fields and table-list embedding unchanged.

- `src/ui/blueprint/manage_connections/sqlite_connection_display/sqlite_connection_display.blp`
  1. Add the header-size label and spinner containers to the top summary card.
  2. Leave the lower table section structure unchanged.
  3. Do not add editable controls.

- `src/ui/blueprint/manage_connections/sqlite_connection_editor/sqlite_connection_editor.blp`
  1. Add the header-size label and spinner containers to the top summary card.
  2. Leave the lower table section structure unchanged.
  3. Do not add editable controls.

### Types, Classes, and Functions

#### Create

- `SqliteHeaderSizeStateV1` in `src/ui/manage_connections/sqlite.rs`
  - Kind: enum
  - Signature: `pub(super) enum SqliteHeaderSizeStateV1`
  - Visibility/export: crate-visible
  - Variants:
    - `Missing`
    - `Loading`
    - `Ready(String)`
    - `Error(String)`
  - Behavior:
    - represent the header size state for both the display and editor
  - Usage:
    - passed into the header widgets to drive the visible size state

- `calculate_sqlite_header_size_state` in `src/ui/manage_connections/sqlite.rs`
  - Kind: function
  - Signature: `pub(super) fn calculate_sqlite_header_size_state(profile: &ConnectionProfile, loading: bool) -> SqliteHeaderSizeStateV1`
  - Visibility/export: crate-visible
  - Inputs:
    - the current connection profile
    - whether the size calculation is currently in progress
  - Output/return value:
    - the correct header-size state for the UI
  - Behavior:
    - return `Missing` when no database file is selected
    - return `Loading` when the caller says the calculation is in progress
    - return `Ready` with formatted size text when the calculation succeeds
    - return `Error` when size calculation fails
  - Usage:
    - called by the editor and display widgets

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  - Existing test name: `constructs_sqlite_connection_display_with_read_only_summary_rows`
  - New test name: `constructs_sqlite_connection_display_with_header_size_state_and_table_widget`
  - Test type: unit
  - Required changes:
    1. Add assertions for the header size states `-`, spinner, ready text, and error text.
    2. Add an assertion that the error state exposes the full message via tooltip text.
    3. Keep the existing read-only and table-list assertions unchanged.
  - Expect:
    - the display can show all header size states correctly

- Test file: `src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs`
  - Existing test name: `constructs_sqlite_connection_editor_with_file_row_and_metadata_summary`
  - New test name: `constructs_sqlite_connection_editor_with_header_size_state_and_table_widget`
  - Test type: unit
  - Required changes:
    1. Add assertions for the header size states `-`, spinner, ready text, and error text.
    2. Add an assertion that the error state exposes the full message via tooltip text.
    3. Keep the existing editable-field assertions unchanged.
  - Expect:
    - the editor can show the header size in all four states

## Implementation Instructions

1. Add a shared header-size state model in `src/ui/manage_connections/sqlite.rs`.
2. Use that state in both the SQLite display and editor to drive the header size label/spinner/error appearance.
3. Keep the SQLite table list widget reuse unchanged from the previous ticket.
4. Ensure the error state uses dangerous styling and shows the full message in a tooltip.

## Acceptance Criteria

- [ ] The SQLite display shows `-`, spinner, formatted size, and `Error` header states.
- [ ] The SQLite editor shows the same header-size states.
- [ ] The error state uses dangerous styling and exposes the full error message in a tooltip.
- [ ] The table list widget remains separate and unchanged by this ticket.

## Out of Scope

- Do not change the ODBC display widget.
- Do not change the manage-dialog shell.
- Do not change the table list widget layout.
- Do not change SQLite file inspection beyond what is needed to compute the header size state.
- Do not add database querying to the reusable table widget.

# Verification

Run these checks after implementing this ticket:

1. Run the focused SQLite display/editor tests:
   `cargo test manage_connections::sqlite_connection_display -- --nocapture`
   `cargo test manage_connections::sqlite_connection_editor -- --nocapture`
   - Expect each command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

3. Manually inspect the SQLite display and editor:
   - Expect the header size to show `-` when no database file is selected.
   - Expect the spinner while the size is being calculated.
   - Expect the formatted size once the calculation completes.
   - Expect `Error` with a tooltip and dangerous styling when the size calculation fails.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
