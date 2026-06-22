# Ticket: Create the reusable AkhConnectionListRow widget

Depends on: `tickets/5a-akh-odbc-connection-display.md`

## Summary

Create the Blueprint-backed list-row widget used by the manage-connections sidebar. This widget should present the existing connection name, description, and driver summary in the same visual shape the sidebar currently uses, but the row shell should come from Blueprint so later sidebar and manage-shell tickets can reuse it.

## Current Behavior

`src/ui/manage_connections.rs` currently builds each connection row imperatively inside `refresh_connections_ui` with a `gtk::Button`, a nested `gtk::Box`, and three labels. The selected-row state is represented by CSS classes applied directly in that function.

## Desired Behavior

Add a reusable `AkhConnectionListRow` widget that:

- renders a single connection row in Blueprint
- shows the connection name, description, and driver
- preserves the current selected-row styling
- preserves the current click-to-select behavior
- remains reusable by the sidebar widget

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the manage-connections Blueprint module tree if it is not already exported by earlier tickets.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the connection list-row submodule.

- `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  1. Create the `AkhConnectionListRow` Blueprint widget wrapper.
  2. Preserve the current row labels and selected-row CSS classes.
  3. Add unit tests for the visible labels and selected styling.

- `src/ui/blueprint/manage_connections/connection_list_row/connection_list_row.blp`
  1. Define the list-row layout in Blueprint DSL.
  2. Include the name, description, and driver labels.
  3. Bind the template children needed by the Rust wrapper.

- `src/ui/manage_connections.rs`
  1. Leave the current sidebar wiring for later tickets; this ticket only creates the reusable row widget.

### Types, Classes, and Functions

#### Create

- `AkhConnectionListRow` in `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  - Kind: GTK subclass / widget wrapper
  - Signature: `pub(crate) struct AkhConnectionListRow`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs: a `ConnectionProfile` and selected state
  - Output/return value: a clickable row widget
  - Behavior:
    - shows the current connection summary values
    - preserves the selected-row styling when selected
    - emits click events for the sidebar to consume
  - Errors/exceptions: Must not throw

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  - Test name: `constructs_connection_list_row_with_selected_state_and_labels`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - create a sample `ConnectionProfile`
  - Action:
    - construct `AkhConnectionListRow`
  - Expect:
    - the widget shows the name, description, and driver labels
    - the selected-row CSS class is present when requested
  - Mocks/fixtures:
    - a sample profile with a non-empty name and description
  - Existing behavior to preserve:
    - the row can be instantiated without a sidebar parent

## Implementation Instructions

1. Create the reusable list-row widget under the new Blueprint manage-connections module tree.
2. Preserve the current row summary text and selected styling.
3. Keep the row clickable so the sidebar can wire selection changes later.

## Acceptance Criteria

- [x] `AkhConnectionListRow` exists as a Blueprint-backed widget.
- [x] The widget shows the current connection summary labels.
- [x] The widget applies the selected styling when selected.
- [x] The widget can be instantiated in a GTK unit test.

## Out of Scope

- Do not wire the widget into the sidebar yet.
- Do not change the sidebar shell.
- Do not change the connection display widgets.
- Do not change the editor widgets.

# Verification

Run these checks after implementing this ticket:

1. Run the focused row-widget tests:
   `cargo test manage_connections::connection_list_row -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
