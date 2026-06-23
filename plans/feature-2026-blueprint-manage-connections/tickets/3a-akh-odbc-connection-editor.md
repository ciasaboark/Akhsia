# Ticket: Create the reusable AkhOdbcConnectionEditor shell

Depends on: `tickets/2a-akh-sqlite-connection-editor.md`

## Summary

Create the Blueprint-backed ODBC connection editor shell that will be used in the Connection tab of the add/edit dialogs. This ticket only builds the boxed-list layout, the static control rows, and the dynamic field host container. The next ticket will move the driver-dependent field generation and rebuild logic into the widget module.

## Current Behavior

`src/ui/manage_connections.rs` currently builds the ODBC-capable connection editor imperatively inside `show_connection_editor_dialog`. That code owns the driver selector, the name and description entries, the schema-support checkbox, the dynamic field host, and the save-time validation for required fields.

## Desired Behavior

Add a reusable `AkhOdbcConnectionEditor` widget that:

- renders the ODBC connection form in a Blueprint template
- uses a boxed-list style connection editor layout
- shows the driver selector, name, and description rows
- shows the schema-support checkbox when the selected driver can use schemas
- provides a dedicated host for the dynamic field rows
- remains reusable by later edit/create dialog shells

The current dynamic field behavior should remain available through the existing imperative helpers until the next ticket moves it into the widget module.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the manage-connections Blueprint module tree.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the ODBC connection editor submodule.

- `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  1. Create the `AkhOdbcConnectionEditor` Blueprint widget wrapper.
  2. Bind the template children needed by the Rust wrapper.
  3. Add unit tests for the boxed-list shell and static control rows.

- `src/ui/blueprint/manage_connections/odbc_connection_editor/odbc_connection_editor.blp`
  1. Define the ODBC editor layout in Blueprint DSL.
  2. Include the driver selector, name, description, schema checkbox, and a dynamic field host container.
  3. Bind the template children needed by the Rust wrapper.

### Types, Classes, and Functions

#### Create

- `AkhOdbcConnectionEditor` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: GTK subclass / widget wrapper
  - Signature: `pub(crate) struct AkhOdbcConnectionEditor`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs: an optional existing `ConnectionProfile`
  - Output/return value: a Blueprint-backed ODBC connection editor shell
  - Behavior:
    - shows the static ODBC editor controls in a boxed-list layout
    - shows a host container for the dynamic field rows
    - preserves the schema-support checkbox behavior
  - Errors/exceptions: Must not throw

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Test name: `constructs_odbc_connection_editor_with_static_rows_and_dynamic_host`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - create a sample ODBC `ConnectionProfile` with a known driver name
  - Action:
    - construct `AkhOdbcConnectionEditor`
  - Expect:
    - the widget contains the driver selector
    - the widget contains the name and description rows
    - the widget contains the schema-support control for non-SQLite drivers
    - the widget contains a host container for dynamic fields
  - Mocks/fixtures:
    - a sample ODBC profile such as PostgreSQL or Snowflake
  - Existing behavior to preserve:
    - the widget can be instantiated without connecting to a live database

## Implementation Instructions

1. Create the ODBC editor widget shell under the new Blueprint manage-connections module tree.
2. Preserve the current static control rows and boxed-list layout.
3. Leave the dynamic field generation for the next ticket.

## Acceptance Criteria

- [x] `AkhOdbcConnectionEditor` exists as a Blueprint-backed widget.
- [x] The widget shows the driver selector, schema toggle, and static control rows.
- [x] The widget provides a host for the dynamic field rows.
- [x] The widget can be instantiated in a GTK unit test.

## Out of Scope

- Do not wire the widget into the edit/create dialogs yet.
- Do not move the dynamic field logic into this ticket.
- Do not change the SQLite editor widget.
- Do not change the display widgets.
- Do not change the manage window shell.

# Verification

Run these checks after implementing this ticket:

1. Run the focused ODBC editor shell tests:
   `cargo test manage_connections::odbc_connection_editor -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
