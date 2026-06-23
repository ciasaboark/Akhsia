# Ticket: Reformat the ODBC summary top section to match the SQLite detail layout

Depends on: `tickets/5a-akh-odbc-connection-display.md`

## Summary

The top section of the ODBC connection display uses a simple vertical label/value presentation, which makes it look visually different from the SQLite summary card used elsewhere in the manage-connections shell. The bottom schema block is fine, but the top ODBC section should be reformatted to match the SQLite summary style more closely.

Update only the top ODBC summary section so it uses the same structured, card-like details layout as the SQLite summary. The schema summary block below it must remain unchanged.

## Current Behavior

`src/ui/blueprint/manage_connections/odbc_connection_display/mod.rs` renders the ODBC details into a `gtk::Grid` with separate labels and values, but the top section does not use the same boxed-list/details presentation as the SQLite summary. The result looks flatter and less visually aligned with the rest of the manage window.

## Desired Behavior

Update the ODBC display so that:

- the top name/description/driver/field summary area uses the same structured detail layout as the SQLite summary
- the visible values and masking behavior remain unchanged
- the schema summary section below the top details remains exactly as it is today
- no editable controls are introduced
- the widget still renders as read-only

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/odbc_connection_display/mod.rs`
  1. Rework the top detail presentation to use the same card-like layout pattern as the SQLite summary instead of the current flat grid.
  2. Keep the name, description, driver, and ODBC field values unchanged.
  3. Leave the schema summary host and schema block behavior unchanged.

- `src/ui/blueprint/manage_connections/odbc_connection_display/odbc_connection_display.blp`
  1. Adjust the top layout to use a structure similar to the SQLite display summary container.
  2. Keep the schema summary host below the top section.
  3. Do not add any editable controls.

### Types, Classes, and Functions

#### Update

- `AkhOdbcConnectionDisplay` in `src/ui/blueprint/manage_connections/odbc_connection_display/mod.rs`
  - Kind: class
  - Required changes:
    1. Reformat the top detail section so it visually matches the SQLite display summary style.
    2. Preserve the field masking and value rendering rules.
    3. Leave the schema summary host intact.
  - Behavior to preserve:
    - the widget remains read-only
    - the schema summary continues to render below the top summary block

- `AkhOdbcConnectionDisplay::set_profile` in `src/ui/blueprint/manage_connections/odbc_connection_display/mod.rs`
  - Kind: function
  - Current signature: `pub(crate) fn set_profile(&self, profile: &ConnectionProfile)`
  - New signature: unchanged
  - Required changes:
    1. Preserve the existing value population and secret-masking logic.
    2. Preserve the schema summary update behavior.
    3. Update only the layout plumbing needed to match the SQLite presentation.
  - Behavior to preserve:
    - field values remain read-only
    - secret fields remain masked with the same visible text

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/odbc_connection_display/mod.rs`
  - Existing test name: `constructs_odbc_connection_display_with_read_only_summary_rows`
  - New test name: `constructs_odbc_connection_display_with_card_like_detail_layout`
  - Test type: unit
  - Required changes:
    1. Keep the existing assertions for field values and secret masking unchanged.
    2. Add an assertion that the top section uses the same structured layout style as the SQLite display.
    3. Keep the schema summary assertions unchanged.
  - Expect:
    - the ODBC display still renders the same data
    - the top section visually matches the SQLite summary layout more closely
  - Existing behavior to preserve:
    - the widget remains read-only and still masks secrets

## Implementation Instructions

1. Rework the ODBC display's top detail section so it follows the same structured presentation used by the SQLite summary.
2. Keep the actual values, masking, and schema summary behavior unchanged.
3. Update the ODBC display test so it still proves the content is correct while also checking the new layout shape.

## Acceptance Criteria

- [x] The ODBC top summary section visually matches the SQLite detail layout more closely.
- [x] The displayed ODBC field values and masking rules remain unchanged.
- [x] The schema summary section below the top details remains unchanged.
- [x] The ODBC display test covers the new layout shape.

## Out of Scope

- Do not change the SQLite display widget.
- Do not change the schema summary section.
- Do not add editable controls.
- Do not change the underlying connection data model.
- Do not change the manage-dialog shell.

# Verification

Run these checks after implementing this ticket:

1. Run the focused ODBC display test:
   `cargo test manage_connections::odbc_connection_display -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

3. Manually open the manage-connections window and inspect an ODBC profile:
   - Expect the top summary section to visually match the SQLite detail layout more closely.
   - Expect the schema summary block below it to remain unchanged.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
