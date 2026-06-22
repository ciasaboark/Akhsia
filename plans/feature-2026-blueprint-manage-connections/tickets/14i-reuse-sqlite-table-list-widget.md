# Ticket: Reuse the SQLite table list widget in the display and editor

Depends on: `tickets/14h-extract-sqlite-table-list-widget.md`

## Summary

Once the reusable SQLite table list widget exists, the current SQLite details page and the SQLite connection editor should both use it instead of maintaining separate list-rendering code paths. This keeps the visible table output consistent across the manage window and the editor.

This ticket only swaps the existing call sites over to the new widget. It does not add the database-size header states yet.

## Current Behavior

The SQLite display and SQLite editor still render their table summaries using their own direct logic or helper-specific layout. The reusable widget exists after the previous ticket, but the call sites have not yet switched to it.

## Desired Behavior

Update the call sites so that:

- the SQLite connection display uses `AkhSqliteTableList` for its table section
- the SQLite connection editor uses `AkhSqliteTableList` for its table section
- the table data passed to the widget remains precomputed outside the widget
- the widget displays the same table content in both places
- the header database-size behavior is unchanged in this ticket

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  1. Replace the direct table section rendering with `AkhSqliteTableList`.
  2. Keep the top summary card unchanged in this ticket.
  3. Preserve the read-only behavior.

- `src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs`
  1. Replace or embed the current table section with `AkhSqliteTableList`.
  2. Keep the file chooser and metadata behavior unchanged.
  3. Preserve the editor's existing editable fields.

- `src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs`
  1. Add any accessor methods needed by the display/editor tests to verify the call sites are using the widget.
  2. Keep the widget behavior unchanged from the extraction ticket.
  3. Do not add SQLite querying logic.

### Types, Classes, and Functions

#### Update

- `AkhSqliteConnectionDisplay` in `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  - Kind: class
  - Required changes:
    1. Embed the reusable SQLite table list widget for the table section.
    2. Continue to build the top summary card exactly as before.
    3. Preserve read-only behavior.
  - Behavior to preserve:
    - the display still shows the same SQLite summary data

- `AkhSqliteConnectionEditor` in `src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs`
  - Kind: class
  - Required changes:
    1. Embed the reusable SQLite table list widget for the table section.
    2. Preserve the file chooser, metadata, and editable fields.
    3. Do not change the editor's existing connection editing behavior.
  - Behavior to preserve:
    - the editor still allows the same SQLite connection edits

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  - Existing test name: `constructs_sqlite_connection_display_with_read_only_summary_rows`
  - New test name: unchanged
  - Required changes:
    1. Keep the existing display assertions unchanged.
    2. Add assertions that the table section comes from the reusable table list widget.
    3. Keep the read-only checks unchanged.
  - Expect:
    - the display still renders the same output through the shared widget

- Test file: `src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs`
  - Existing test name: `constructs_sqlite_connection_editor_with_file_row_and_metadata_summary`
  - New test name: unchanged
  - Required changes:
    1. Keep the existing editor assertions unchanged.
    2. Add assertions that the table section is present through the reusable widget.
    3. Keep the editable-field checks unchanged.
  - Expect:
    - the editor still renders the same SQLite content using the shared widget

## Implementation Instructions

1. Update the SQLite display and editor to use the new reusable table list widget.
2. Keep the data precomputed outside the widget and pass it in for display.
3. Do not change the header database-size behavior yet.
4. Update the existing tests so they prove the call sites are using the shared widget.

## Acceptance Criteria

- [ ] The SQLite display uses `AkhSqliteTableList`.
- [ ] The SQLite editor uses `AkhSqliteTableList`.
- [ ] The displayed table content remains the same in both places.
- [ ] The header database-size behavior remains unchanged in this ticket.

## Out of Scope

- Do not add database-size header states yet.
- Do not change the ODBC display widget.
- Do not change the manage-dialog shell.
- Do not add SQLite querying logic to the shared table widget.
- Do not change the schema tab visibility behavior.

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
   - Expect both to use the same table list widget.
   - Expect the visible table content to remain unchanged.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
