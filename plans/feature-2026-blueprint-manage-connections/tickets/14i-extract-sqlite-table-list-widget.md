# Ticket: Extract a reusable SQLite table list widget

Depends on: `tickets/14h-sqlite-table-size-grid-layout.md`

## Summary

The SQLite summary and the SQLite editor both need to show the sampled table list, and the list layout is becoming more structured. Rather than duplicating the row-building logic in two places, extract the table list into a reusable Blueprint widget that only renders values passed in from elsewhere.

The new widget must not query SQLite. It should only display table name, row count, and optional physical table size values that are calculated elsewhere and passed in.

## Current Behavior

The SQLite display builds the table list directly inside its own rendering path, and the SQLite editor has no reusable table-list widget it can embed. The table layout is tightly coupled to the current display code.

## Desired Behavior

Create a reusable `AkhSqliteTableList` widget that:

- renders a column-aligned table-like layout for SQLite table summaries
- accepts already-computed table data from the caller
- shows `Table`, `Row Count`, and `Size` columns when size values are provided
- falls back to `Table` and `Row Count` columns when size values are absent
- does not query SQLite or inspect the database itself
- can be embedded by both the SQLite connection display and the SQLite connection editor

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs`
  1. Create the new `AkhSqliteTableList` widget module.
  2. Add a Blueprint template file for the table list widget.
  3. Add public constructor and update methods that accept precomputed table rows and optional size values.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the new `sqlite_table_list` module.
  2. Keep the rest of the manage-connections module tree unchanged.

- `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  1. Replace the direct table-row rendering logic with the reusable table list widget once it exists.
  2. Keep the top summary content unchanged in this ticket.
  3. Keep the display widget read-only.

- `src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs`
  1. Add the reusable table list widget to the editor details area or store it for later reuse, but do not yet change the header size behavior in this ticket.
  2. Keep the rest of the SQLite editor behavior unchanged.
  3. Preserve the file chooser and metadata behavior.

### Types, Classes, and Functions

#### Create

- `AkhSqliteTableList` in `src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs`
  - Kind: class
  - Signature: `pub(crate) struct AkhSqliteTableList`
  - Visibility/export: public wrapper within the crate
  - Inputs:
    - precomputed table summary rows
  - Output/return value:
    - a reusable widget that renders the table list section
  - Behavior:
    - render aligned columns for table name, row count, and optional size
    - render a two-column fallback when size values are absent
    - never query SQLite on its own
  - Errors/exceptions:
    - must not throw
  - Usage:
    - embed in the SQLite display and SQLite editor follow-up tickets

- `SqliteTableListRowV1` in `src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs`
  - Kind: struct
  - Signature: `pub(crate) struct SqliteTableListRowV1`
  - Visibility/export: crate-visible
  - Inputs:
    - table name
    - row count
    - optional table size
  - Output/return value:
    - a normalized row model for the widget
  - Behavior:
    - store the values needed for display only
    - keep the size field optional
  - Usage:
    - passed into the table list widget constructor

#### Update

- `SqliteTableSummary` in `src/ui/manage_connections/sqlite.rs`
  - Kind: struct
  - Required changes:
    1. Keep the size field optional so the widget can fall back cleanly.
    2. Preserve the existing row count and name data.
    3. Leave the SQLite inspection logic in place.
  - Behavior to preserve:
    - the summary still reports the same sampled tables

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs`
  - Test name: `constructs_sqlite_table_list_with_three_column_and_two_column_modes`
  - Test type: unit
  - Setup:
    - create a sample set of table rows with sizes present
    - create a second sample set with sizes omitted
  - Action:
    - construct the widget with each sample set
  - Expect:
    - the widget renders a three-column layout when sizes are present
    - the widget renders a two-column layout when sizes are absent
  - Mocks/fixtures:
    - precomputed SQLite table summary rows
  - Existing behavior to preserve:
    - the widget remains read-only and display-only

#### Update

- Test file: `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  - Existing test name: `constructs_sqlite_connection_display_with_read_only_summary_rows`
  - New test name: unchanged
  - Required changes:
    1. Keep the existing summary assertions unchanged.
    2. Update the table-list assertions so they refer to the reusable table list widget.
    3. Keep the read-only checks unchanged.
  - Expect:
    - the display widget still renders the table information through the extracted widget
  - Existing behavior to preserve:
    - the display widget still shows the same table sample content

## Implementation Instructions

1. Create a new reusable `AkhSqliteTableList` widget that renders precomputed table rows only.
2. Make the widget support both the three-column and two-column fallback layouts.
3. Update the SQLite display and editor to use the new widget shape where appropriate, but do not change the header size behavior yet.
4. Do not add any SQLite querying logic to the new widget.

## Acceptance Criteria

- [ ] A reusable `AkhSqliteTableList` widget exists.
- [ ] The widget renders three columns when sizes are provided.
- [ ] The widget falls back to two columns when sizes are absent.
- [ ] The widget does not query SQLite itself.
- [ ] The SQLite display can use the new widget without changing its top summary behavior.

## Out of Scope

- Do not change the SQLite header size state yet.
- Do not change the ODBC display widget.
- Do not change the manage-dialog shell.
- Do not add database access to the new widget.
- Do not change the create/edit dialog schema visibility behavior.

# Verification

Run these checks after implementing this ticket:

1. Run the focused SQLite table-list test:
   `cargo test manage_connections::sqlite_table_list -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

3. Manually inspect the SQLite display/editor table list:
   - Expect the table list to render from the reusable widget.
   - Expect the widget to show either a three-column or two-column layout depending on whether size data is present.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
