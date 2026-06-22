# Ticket: Create the reusable AkhSqliteConnectionEditor widget

Depends on: `tickets/1a-akh-connection-schema-editor.md`

## Summary

Create the Blueprint-backed SQLite connection editor widget that will be used in the Connection tab of the add/edit dialogs. This widget should keep the current SQLite-specific field behavior, including the database-file chooser row and the metadata summary below it, but the widget shell itself must come from Blueprint.

## Current Behavior

`src/ui/manage_connections.rs` currently builds the SQLite-specific connection editor imperatively inside `show_connection_editor_dialog`, with helper support from `src/ui/manage_connections/sqlite.rs`. The SQLite path currently depends on a GTK grid, manual labels, and a browse button row built in Rust.

## Desired Behavior

Add a reusable `AkhSqliteConnectionEditor` widget that:

- renders the SQLite connection form in a Blueprint template
- uses a boxed-list style connection editor layout
- shows the connection name and description fields
- shows the driver as SQLite without exposing driver selection in this widget
- renders the SQLite database-file browse row
- preserves the metadata summary below the database-file row
- preserves the current SQLite file chooser behavior and validation text
- remains reusable by later edit/create dialog shells

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the manage-connections Blueprint module tree if it is not already exported by the previous ticket.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the SQLite connection editor submodule.

- `src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs`
  1. Create the `AkhSqliteConnectionEditor` Blueprint widget wrapper.
  2. Preserve the current SQLite database-file browse row and metadata summary behavior.
  3. Add unit tests for the widget layout and SQLite-specific row wiring.

- `src/ui/blueprint/manage_connections/sqlite_connection_editor/sqlite_connection_editor.blp`
  1. Define the SQLite editor layout in Blueprint DSL.
  2. Include the name, description, driver, file-path, and metadata rows.
  3. Bind the template children needed by the Rust wrapper.

- `src/ui/manage_connections/sqlite.rs`
  1. Reuse the existing file chooser and metadata helper functions from the new widget wrapper.
  2. Keep the SQLite file chooser behavior unchanged.

- `src/ui/manage_connections.rs`
  1. Leave the generic editor flow in place for later tickets; this ticket only creates the reusable SQLite editor widget and the helpers it needs.

### Types, Classes, and Functions

#### Create

- `AkhSqliteConnectionEditor` in `src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs`
  - Kind: GTK subclass / widget wrapper
  - Signature: `pub(crate) struct AkhSqliteConnectionEditor`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs: an optional existing `ConnectionProfile`
  - Output/return value: a Blueprint-backed SQLite connection editor widget
  - Behavior:
    - shows the SQLite connection fields in a boxed-list layout
    - uses the current SQLite browse button behavior
    - preserves the metadata summary under the file row
  - Errors/exceptions: Must not throw

#### Update

- `src/ui/manage_connections/sqlite.rs`
  - Kind: helper module
  - Required changes:
    1. Keep the current SQLite metadata and file chooser helpers available to the new widget wrapper.
    2. Do not change the SQLite metadata rules or browse behavior.
    3. Preserve the existing public(super) helper behavior.

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/sqlite_connection_editor/mod.rs`
  - Test name: `constructs_sqlite_connection_editor_with_file_row_and_metadata_summary`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - create a sample SQLite `ConnectionProfile` with a database file field
  - Action:
    - construct `AkhSqliteConnectionEditor`
  - Expect:
    - the widget contains the SQLite file browse row
    - the metadata summary label exists
    - the name and description fields are present in the widget shell
  - Mocks/fixtures:
    - a temporary or dummy SQLite profile with a known database-file path
  - Existing behavior to preserve:
    - the widget can be instantiated without opening a real database during construction

## Implementation Instructions

1. Create the SQLite editor widget under the new Blueprint manage-connections module tree.
2. Use a Blueprint boxed-list layout for the connection form.
3. Reuse the existing SQLite browse and metadata helper behavior from `sqlite.rs`.
4. Keep the widget reusable by later edit/create dialog shells.

## Acceptance Criteria

- [x] `AkhSqliteConnectionEditor` exists as a Blueprint-backed widget.
- [x] The widget shows the SQLite file chooser row and metadata summary.
- [x] The widget can be instantiated in a GTK unit test.
- [x] The existing SQLite chooser behavior remains unchanged.

## Out of Scope

- Do not add the ODBC dynamic field logic in this ticket.
- Do not wire the widget into the edit/create dialogs yet.
- Do not change the schema editor widget.
- Do not change the manage window shell.

# Verification

Run these checks after implementing this ticket:

1. Run the focused SQLite editor tests:
   `cargo test manage_connections::sqlite_connection_editor -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
