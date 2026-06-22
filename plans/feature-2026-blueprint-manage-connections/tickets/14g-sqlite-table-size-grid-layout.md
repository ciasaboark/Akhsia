# Ticket: Show SQLite table sizes in a column-aligned table and fall back when `dbstat` is unavailable

Depends on: `tickets/4a-akh-sqlite-connection-display.md`

## Summary

The SQLite connection summary currently shows the file details in a top card and then lists tables in a simple vertical text block below it. That makes the tables harder to scan, and the current output does not show per-table size information even when SQLite can provide it.

Update the SQLite details so the top card includes the file size, and the tables section below it becomes a column-aligned table with `Table`, `Row Count`, and `Size` columns when SQLite's `dbstat` virtual table is available. If `dbstat` is not available in the local SQLite build, fall back to a two-column layout that shows only `Table` and `Row Count`.

## Current Behavior

`src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs` currently renders:

- a top summary area with the connection metadata and database file path
- a plain text list of tables below that
- no per-table size column
- no fallback behavior if size information is unavailable

The existing SQLite summary helpers in `src/ui/manage_connections/sqlite.rs` already compute file size and sample table row counts, but they do not expose table-size data or a table-like UI layout for the table summary block.

## Desired Behavior

Update the SQLite display so that:

- the top summary card includes the database file size
- the tables section uses a column-aligned layout with the headers `Table`, `Row Count`, and `Size` when size information can be obtained
- each table row aligns its columns to the same widths as the header
- the displayed table sizes represent physical SQLite page usage, not a row-by-row logical byte sum
- if the `dbstat` virtual table is unavailable, the tables section falls back to a two-column layout with only `Table` and `Row Count`
- the rest of the SQLite summary display remains read-only and visually consistent with the current manage window

## Implementation Inventory

### Files to Change

- `src/ui/manage_connections/sqlite.rs`
  1. Extend `SqliteDatabaseSummary` so it can represent per-table physical size information when available.
  2. Add a `table_size_bytes` field or equivalent to `SqliteTableSummary`, using `Option<u64>` so the layout can fall back cleanly when `dbstat` is not available.
  3. Update `inspect_database` so it attempts to query `dbstat` for each sampled table and stores the size when available, but leaves the size as `None` if the `dbstat` query is unavailable or fails.

- `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  1. Update the top summary card so it includes the SQLite file size.
  2. Replace the plain vertical table text block with a column-aligned table-like layout that can render 3 columns when table size exists and 2 columns when it does not.
  3. Keep the existing read-only behavior and file metadata text unchanged except for moving the file-size text into the top card.

- `src/ui/blueprint/manage_connections/sqlite_connection_display/sqlite_connection_display.blp`
  1. Add the layout containers needed to render the new table header row and aligned table rows.
  2. Keep the existing summary list and metadata section structure, but update the table section to support the two-column fallback and three-column full layout.
  3. Keep the widget read-only and do not add editable controls.

### Types, Classes, and Functions

#### Update

- `SqliteDatabaseSummary` in `src/ui/manage_connections/sqlite.rs`
  - Kind: struct
  - Current fields: `file_size_bytes`, `sampled_tables`, `total_table_count`
  - New fields: unchanged or extended only as needed for table-size support
  - Required changes:
    1. Continue to report the file size and total table count.
    2. Preserve the sampled-table ordering.
    3. Support per-table physical size metadata for the display layer.
  - Behavior to preserve:
    - the summary still describes the same SQLite file

- `SqliteTableSummary` in `src/ui/manage_connections/sqlite.rs`
  - Kind: struct
  - Current fields: `name`, `row_count`
  - New fields: `name`, `row_count`, `table_size_bytes: Option<u64>`
  - Required changes:
    1. Store the table size as an optional physical byte count.
    2. Leave row count and name unchanged.
    3. Preserve natural sorting and sampling behavior.
  - Behavior to preserve:
    - tables remain ordered the same way they are now

- `inspect_database` in `src/ui/manage_connections/sqlite.rs`
  - Kind: function
  - Current signature: `fn inspect_database(database_path: &str) -> Result<SqliteDatabaseSummary, String>`
  - New signature: unchanged
  - Required changes:
    1. Query SQLite metadata as before.
    2. Attempt to collect physical table size information from `dbstat` for each sampled table.
    3. Leave the table-size field unset when `dbstat` is not available or returns an error for that table.
  - Behavior to preserve:
    - the existing file access and row-count sampling behavior

- `AkhSqliteConnectionDisplay::set_profile` in `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  - Kind: function
  - Current signature: `pub(crate) fn set_profile(&self, profile: &ConnectionProfile)`
  - New signature: unchanged
  - Required changes:
    1. Move the SQLite file size text into the top summary card.
    2. Rebuild the tables section using aligned columns rather than a simple free-form text block.
    3. Keep the read-only summary and metadata behavior unchanged.
  - Behavior to preserve:
    - the widget still shows the database path and metadata summary

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  - Existing test name: `constructs_sqlite_connection_display_with_read_only_summary_rows`
  - New test name: `constructs_sqlite_connection_display_with_read_only_summary_and_table_grid`
  - Test type: unit
  - Required changes:
    1. Keep the existing assertions for the connection name, description, driver, file path, and metadata summary.
    2. Add an assertion that the top summary includes the file size text.
    3. Add assertions that the table section renders as aligned columns and that the fallback path still works when size information is absent.
  - Expect:
    - the top summary includes file size
    - the table section becomes a column-aligned table-like layout
    - the fallback still renders a two-column layout when size data is unavailable
  - Existing behavior to preserve:
    - the widget remains read-only and still avoids editable controls

## Implementation Instructions

1. Extend the SQLite inspection helper to capture per-table physical size information when `dbstat` can provide it.
2. Move the file-size text into the top summary card.
3. Rebuild the tables section as a column-aligned layout with a three-column mode and a two-column fallback mode.
4. Keep the summary widget read-only and preserve the existing row-count sampling and ordering.
5. Update the SQLite display test so it proves both the table-grid layout and the fallback behavior.

## Acceptance Criteria

- [ ] The top SQLite summary card includes the database file size.
- [ ] The tables section renders in a column-aligned table layout when per-table size data is available.
- [ ] The tables section falls back to a two-column layout when `dbstat` is unavailable.
- [ ] The SQLite display test covers the new top-summary and table-layout behavior.

## Out of Scope

- Do not change the ODBC display widget.
- Do not change the manage-dialog shell.
- Do not change the SQLite file chooser editor widget.
- Do not switch to logical row-by-row size estimation.
- Do not add editable controls.

# Verification

Run these checks after implementing this ticket:

1. Run the focused SQLite display test:
   `cargo test manage_connections::sqlite_connection_display -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

3. Manually inspect the SQLite connection display:
   - Expect the file size to appear in the top summary card.
   - Expect the tables section to render in aligned columns when size data is available.
   - Expect the tables section to fall back to the two-column layout when `dbstat` is not available.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
