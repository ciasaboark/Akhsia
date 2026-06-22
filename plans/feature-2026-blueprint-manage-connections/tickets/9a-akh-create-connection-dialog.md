# Ticket: Create the reusable AkhCreateConnectionDialog shell

Depends on: `tickets/8a-akh-edit-connection-dialog.md`

## Summary

Create the Blueprint-backed dialog shell for creating a new connection. This shell should host the reusable connection editor widget for the selected connection type and the reusable schema editor widget in a tabbed layout, while preserving the current add-mode validation rules and driver switching behavior.

## Current Behavior

`src/ui/manage_connections.rs` currently constructs the add-mode dialog imperatively inside `show_connection_editor_dialog` when it is called in add mode. The function builds the window, driver selector, tabs, footer buttons, validation, and dynamic fields in one large block.

## Desired Behavior

Add a reusable `AkhCreateConnectionDialog` widget that:

- uses normal window chrome, not a custom titlebar
- starts in add mode with a driver selector
- swaps between the SQLite and ODBC editor widgets when the driver changes
- hosts `AkhConnectionSchemaEditor` in a `Schema` tab when schemas are supported
- preserves the current required-field and unique-name validation behavior
- preserves the current add-mode save behavior

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the manage-connections Blueprint module tree if it is not already exported by earlier tickets.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the create-dialog submodule.

- `src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs`
  1. Create the `AkhCreateConnectionDialog` Blueprint widget wrapper.
  2. Switch between the SQLite and ODBC editor widgets when the selected driver changes.
  3. Host `AkhConnectionSchemaEditor` in the Schema tab when the selected driver can support schemas.
  4. Add unit tests for the driver switching and tab visibility.

- `src/ui/blueprint/manage_connections/create_connection_dialog/create_connection_dialog.blp`
  1. Define the create dialog shell layout in Blueprint DSL.
  2. Include the driver selector, tabbed Connection/Schema layout, and footer buttons.
  3. Bind the template children needed by the Rust wrapper.

- `src/ui/manage_connections.rs`
  1. Update the add-mode path in `show_connection_editor_dialog` to construct `AkhCreateConnectionDialog`.
  2. Preserve the current add-mode validation and save behavior.
  3. Keep the edit-mode branch unchanged in this ticket.

### Types, Classes, and Functions

#### Create

- `AkhCreateConnectionDialog` in `src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs`
  - Kind: GTK subclass / dialog wrapper
  - Signature: `pub(crate) struct AkhCreateConnectionDialog`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs:
    - the current connection profile list
    - the next available connection id
    - the selected driver
    - the save callback used by the current add flow
  - Output/return value: a Blueprint-backed modal create dialog
  - Behavior:
    - starts in add mode with a driver selector
    - swaps between SQLite and ODBC editors
    - preserves the current required-field validation rules
  - Errors/exceptions: Must not throw

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs`
  - Test name: `constructs_create_dialog_with_driver_switching_and_schema_tab_visibility`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - create a minimal connection-profile list and next-id value
  - Action:
    - construct `AkhCreateConnectionDialog`
    - switch the driver between SQLite and ODBC
  - Expect:
    - the dialog swaps between the SQLite and ODBC editor widgets
    - the Schema tab is hidden for SQLite and available for schema-capable ODBC drivers
    - the dialog uses normal window chrome, not a custom titlebar
  - Mocks/fixtures:
    - a minimal profile list and dummy callbacks
  - Existing behavior to preserve:
    - the dialog can be instantiated without opening the full manage window

## Implementation Instructions

1. Create the create dialog shell under the new Blueprint manage-connections module tree.
2. Reuse the new SQLite and ODBC editor widgets rather than rebuilding the form inline.
3. Preserve the current add-mode validation and save behavior.

## Acceptance Criteria

- [x] `AkhCreateConnectionDialog` exists as a Blueprint-backed dialog shell.
- [x] The dialog swaps between SQLite and ODBC editor widgets when the driver changes.
- [x] The dialog hides the Schema tab when SQLite is selected.
- [x] The dialog can be instantiated in a GTK unit test.

## Out of Scope

- Do not wire the manage window yet.
- Do not change the edit dialog shell.
- Do not change the sidebar widget.
- Do not extract the shared action bar helper yet.

# Verification

Run these checks after implementing this ticket:

1. Run the focused create-dialog tests:
   `cargo test manage_connections::create_connection_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
