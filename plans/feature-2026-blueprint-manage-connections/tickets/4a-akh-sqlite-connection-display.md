# Ticket: Create the reusable AkhSqliteConnectionDisplay widget

Depends on: `tickets/3b-akh-odbc-connection-editor-dynamic-fields.md`

## Summary

Create the Blueprint-backed read-only display widget for SQLite connections. This widget will later be used in the manage-connections window content area, where the sidebar selection should show a summary of the selected SQLite connection without exposing edit controls.

## Current Behavior

`src/ui/manage_connections.rs` currently builds the read-only SQLite detail section imperatively inside `build_connection_detail_panel`, using `attach_detail_value_row`, `sqlite::build_detail_section`, and `schemas::build_detail_section`.

## Desired Behavior

Add a reusable `AkhSqliteConnectionDisplay` widget that:

- renders a read-only SQLite connection summary in Blueprint
- shows the connection name, description, and driver
- shows the SQLite database-file value and metadata summary
- preserves the current read-only section text and layout
- remains reusable in the manage-connections content area

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the manage-connections Blueprint module tree if it is not already exported by earlier tickets.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the SQLite display submodule.

- `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  1. Create the `AkhSqliteConnectionDisplay` Blueprint widget wrapper.
  2. Preserve the current SQLite detail-section behavior as a read-only widget.
  3. Add unit tests for the visible labels and metadata summary.

- `src/ui/blueprint/manage_connections/sqlite_connection_display/sqlite_connection_display.blp`
  1. Define the read-only SQLite display layout in Blueprint DSL.
  2. Include the name, description, driver, file summary, and metadata summary rows.
  3. Bind the template children needed by the Rust wrapper.

- `src/ui/manage_connections.rs`
  1. Leave the manage-window shell wiring for later tickets; this ticket only creates the reusable display widget.

- `src/ui/manage_connections/sqlite.rs`
  1. Reuse the existing SQLite summary helpers from the new widget wrapper.

### Types, Classes, and Functions

#### Create

- `AkhSqliteConnectionDisplay` in `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  - Kind: GTK subclass / widget wrapper
  - Signature: `pub(crate) struct AkhSqliteConnectionDisplay`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs: a `ConnectionProfile`
  - Output/return value: a read-only SQLite connection summary widget
  - Behavior:
    - shows the current SQLite connection summary values
    - does not expose edit controls
  - Errors/exceptions: Must not throw

#### Update

- `src/ui/manage_connections.rs`
  - Kind: caller integration placeholder
  - Required changes:
    1. Keep the current connection-detail behavior available until the shell ticket swaps it over.
    2. Do not change the manage window yet in this ticket.

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/sqlite_connection_display/mod.rs`
  - Test name: `constructs_sqlite_connection_display_with_read_only_summary_rows`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - create a sample SQLite `ConnectionProfile`
  - Action:
    - construct `AkhSqliteConnectionDisplay`
  - Expect:
    - the widget shows the name, description, driver, and database summary labels
    - no edit controls are present
  - Mocks/fixtures:
    - a sample SQLite profile with a database-file field
  - Existing behavior to preserve:
    - the widget can be instantiated without a live SQLite connection

## Implementation Instructions

1. Create the read-only SQLite display widget under the new Blueprint manage-connections module tree.
2. Reuse the current SQLite summary helpers for the file and metadata text.
3. Preserve the current read-only content behavior without adding edit controls.

## Acceptance Criteria

- [ ] `AkhSqliteConnectionDisplay` exists as a Blueprint-backed widget.
- [ ] The widget shows the SQLite connection summary without edit controls.
- [ ] The widget can be instantiated in a GTK unit test.

## Out of Scope

- Do not wire the widget into the manage window yet.
- Do not change the SQLite editor widget.
- Do not change the ODBC display widget.
- Do not change the schema editor widget.

# Verification

Run these checks after implementing this ticket:

1. Run the focused SQLite display tests:
   `cargo test manage_connections::sqlite_connection_display -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
