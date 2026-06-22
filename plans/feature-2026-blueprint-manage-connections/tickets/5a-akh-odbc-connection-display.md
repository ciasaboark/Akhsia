# Ticket: Create the reusable AkhOdbcConnectionDisplay widget

Depends on: `tickets/4a-akh-sqlite-connection-display.md`

## Summary

Create the Blueprint-backed read-only display widget for ODBC connections. This widget will later be used in the manage-connections window content area, where the sidebar selection should show a summary of the selected ODBC connection without exposing edit controls.

## Current Behavior

`src/ui/manage_connections.rs` currently builds the read-only connection detail panel imperatively inside `build_connection_detail_panel`, showing the profile fields plus the schema detail section. There is no Blueprint-backed read-only ODBC summary widget yet.

## Desired Behavior

Add a reusable `AkhOdbcConnectionDisplay` widget that:

- renders a read-only ODBC connection summary in Blueprint
- shows the connection name, description, and driver
- shows the ODBC field values in a readable list
- shows the schema summary section when the profile supports schemas
- preserves the current read-only section text and layout
- remains reusable in the manage-connections content area

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the manage-connections Blueprint module tree if it is not already exported by earlier tickets.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the ODBC display submodule.

- `src/ui/blueprint/manage_connections/odbc_connection_display/mod.rs`
  1. Create the `AkhOdbcConnectionDisplay` Blueprint widget wrapper.
  2. Preserve the current ODBC detail-panel behavior as a read-only widget.
  3. Add unit tests for the visible labels and schema summary section.

- `src/ui/blueprint/manage_connections/odbc_connection_display/odbc_connection_display.blp`
  1. Define the read-only ODBC display layout in Blueprint DSL.
  2. Include the name, description, driver, field-value list, and schema summary area.
  3. Bind the template children needed by the Rust wrapper.

- `src/ui/manage_connections.rs`
  1. Leave the manage-window shell wiring for later tickets; this ticket only creates the reusable display widget.

- `src/ui/manage_connections/schemas.rs`
  1. Reuse the existing schema summary helper from the new widget wrapper.

### Types, Classes, and Functions

#### Create

- `AkhOdbcConnectionDisplay` in `src/ui/blueprint/manage_connections/odbc_connection_display/mod.rs`
  - Kind: GTK subclass / widget wrapper
  - Signature: `pub(crate) struct AkhOdbcConnectionDisplay`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs: a `ConnectionProfile`
  - Output/return value: a read-only ODBC connection summary widget
  - Behavior:
    - shows the current ODBC connection summary values
    - includes the schema summary when schemas are supported
    - does not expose edit controls
  - Errors/exceptions: Must not throw

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/odbc_connection_display/mod.rs`
  - Test name: `constructs_odbc_connection_display_with_field_and_schema_summary_rows`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - create a sample ODBC `ConnectionProfile`
  - Action:
    - construct `AkhOdbcConnectionDisplay`
  - Expect:
    - the widget shows the name, description, driver, and ODBC field values
    - the schema summary appears when the profile supports schemas
    - no edit controls are present
  - Mocks/fixtures:
    - a sample ODBC profile with a few named fields and a schema-enabled configuration
  - Existing behavior to preserve:
    - the widget can be instantiated without a live database connection

## Implementation Instructions

1. Create the read-only ODBC display widget under the new Blueprint manage-connections module tree.
2. Reuse the current schema summary helper for the schema section text.
3. Preserve the current read-only content behavior without adding edit controls.

## Acceptance Criteria

- [ ] `AkhOdbcConnectionDisplay` exists as a Blueprint-backed widget.
- [ ] The widget shows the ODBC connection summary without edit controls.
- [ ] The widget can be instantiated in a GTK unit test.

## Out of Scope

- Do not wire the widget into the manage window yet.
- Do not change the SQLite display widget.
- Do not change the editor widgets.
- Do not change the schema editor widget.

# Verification

Run these checks after implementing this ticket:

1. Run the focused ODBC display tests:
   `cargo test manage_connections::odbc_connection_display -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
