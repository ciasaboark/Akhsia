# Ticket: Create the reusable AkhEditConnectionDialog shell

Depends on: `tickets/7a-akh-connection-sidebar.md`

## Summary

Create the Blueprint-backed dialog shell for editing an existing connection. This shell should host the reusable connection editor widget for the selected connection type and the reusable schema editor widget in a tabbed layout, while preserving the current modal edit flow and save-time validation rules.

## Current Behavior

`src/ui/manage_connections.rs` currently constructs the edit dialog imperatively inside `show_connection_editor_dialog` when it is called in edit mode. The function builds the window, tabs, footer buttons, validation, and save behavior in one large block.

## Desired Behavior

Add a reusable `AkhEditConnectionDialog` widget that:

- uses normal window chrome, not a custom titlebar
- hosts the existing connection editor content in a `Connection` tab
- hosts `AkhConnectionSchemaEditor` in a `Schema` tab
- preserves the current modal edit behavior
- preserves the current required-field and unique-name validation behavior
- saves the updated `ConnectionProfile` back through the existing edit flow

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the manage-connections Blueprint module tree if it is not already exported by earlier tickets.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the edit-dialog submodule.

- `src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs`
  1. Create the `AkhEditConnectionDialog` Blueprint widget wrapper.
  2. Host the correct connection editor widget for the selected profile type.
  3. Host `AkhConnectionSchemaEditor` in the Schema tab.
  4. Add unit tests for the tabs, footer buttons, and edit-mode wiring.

- `src/ui/blueprint/manage_connections/edit_connection_dialog/edit_connection_dialog.blp`
  1. Define the edit dialog shell layout in Blueprint DSL.
  2. Include the tabbed Connection/Schema layout and the footer action buttons.
  3. Bind the template children needed by the Rust wrapper.

- `src/ui/manage_connections.rs`
  1. Update the edit-mode path in `show_connection_editor_dialog` to construct `AkhEditConnectionDialog`.
  2. Preserve the existing edit-mode validation and save behavior.
  3. Keep the add-mode behavior unchanged in this ticket.

### Types, Classes, and Functions

#### Create

- `AkhEditConnectionDialog` in `src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs`
  - Kind: GTK subclass / dialog wrapper
  - Signature: `pub(crate) struct AkhEditConnectionDialog`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs:
    - the existing `ConnectionProfile`
    - the current connection profile list
    - the selected connection id
    - the save callback used by the current edit flow
  - Output/return value: a Blueprint-backed modal edit dialog
  - Behavior:
    - shows the Connection and Schema tabs
    - uses the correct editor widget for the selected profile
    - preserves the current save validation rules
  - Errors/exceptions: Must not throw

#### Update

- `show_connection_editor_dialog` in `src/ui/manage_connections.rs`
  - Kind: function
  - Current signature: `fn show_connection_editor_dialog(...)`
  - New signature: unchanged
  - Required changes:
    1. Replace the edit-mode dialog shell with `AkhEditConnectionDialog`.
    2. Keep the current edit-mode validation and save behavior unchanged.
    3. Keep the add-mode branch intact for the next ticket.
  - Behavior to preserve:
    - edit mode still opens modally relative to the same parent window
    - the Save button still updates the existing connection

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs`
  - Test name: `constructs_edit_dialog_with_connection_and_schema_tabs`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - create a sample existing `ConnectionProfile`
  - Action:
    - construct `AkhEditConnectionDialog`
  - Expect:
    - the dialog contains `Connection` and `Schema` tabs
    - the tab content includes the editor and schema editor widgets
    - the dialog uses normal window chrome, not a custom titlebar
  - Mocks/fixtures:
    - a sample SQLite profile or ODBC profile, whichever best exercises the edit shell
  - Existing behavior to preserve:
    - the dialog can be instantiated without opening the full manage window

## Implementation Instructions

1. Create the edit dialog shell under the new Blueprint manage-connections module tree.
2. Host the new reusable connection editor and schema editor widgets inside the tab layout.
3. Keep the edit-mode validation and save behavior identical to the current edit flow.

## Acceptance Criteria

- [ ] `AkhEditConnectionDialog` exists as a Blueprint-backed dialog shell.
- [ ] The dialog contains `Connection` and `Schema` tabs.
- [ ] The edit-mode save flow still updates the existing profile.
- [ ] The dialog can be instantiated in a GTK unit test.

## Out of Scope

- Do not wire the create dialog yet.
- Do not wire the manage window yet.
- Do not change the sidebar widget.
- Do not change the shared action bar helper yet.

# Verification

Run these checks after implementing this ticket:

1. Run the focused edit-dialog tests:
   `cargo test manage_connections::edit_connection_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
