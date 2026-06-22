# Ticket: Create the reusable AkhConnectionSidebar widget

Depends on: `tickets/6a-akh-connection-list-row.md`

## Summary

Create the Blueprint-backed sidebar widget that will live on the left side of the manage-connections split view. The sidebar should render the `Connections` heading, the list of saved connections, and the import/add controls that are already present in the current window.

## Current Behavior

`src/ui/manage_connections.rs` currently builds the sidebar imperatively inside `show_manage_connections_window` with a `gtk::Box`, a label-less toolbar, a `gtk::ScrolledWindow`, and a plain `gtk::Box` list container.

## Desired Behavior

Add a reusable `AkhConnectionSidebar` widget that:

- renders the `Connections` title
- renders the saved connection list using `AkhConnectionListRow`
- renders the import connection button
- renders the add connection button
- emits selection changes for the manage shell to consume
- preserves the current list selection styling and spacing
- remains reusable by the top-level manage shell

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the manage-connections Blueprint module tree if it is not already exported by earlier tickets.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the sidebar submodule.

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  1. Create the `AkhConnectionSidebar` Blueprint widget wrapper.
  2. Use `AkhConnectionListRow` for each connection entry.
  3. Add unit tests for the title, list, and button wiring.

- `src/ui/blueprint/manage_connections/sidebar/sidebar.blp`
  1. Define the sidebar layout in Blueprint DSL.
  2. Include the `Connections` title, the scroller, the list container, and the import/add buttons.
  3. Bind the template children needed by the Rust wrapper.

- `src/ui/manage_connections.rs`
  1. Leave the manage window shell wiring for later tickets; this ticket only creates the reusable sidebar widget.

### Types, Classes, and Functions

#### Create

- `AkhConnectionSidebar` in `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Kind: GTK subclass / widget wrapper
  - Signature: `pub(crate) struct AkhConnectionSidebar`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs: a list of `ConnectionProfile` values and the currently selected connection id
  - Output/return value: a Blueprint-backed sidebar widget
  - Behavior:
    - shows the current connection rows
    - exposes import and add button callbacks
    - emits selection changes when a row is clicked
  - Errors/exceptions: Must not throw

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Test name: `constructs_sidebar_with_connections_title_and_action_buttons`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - create a small list of sample `ConnectionProfile` values
  - Action:
    - construct `AkhConnectionSidebar`
  - Expect:
    - the widget shows the `Connections` title
    - the import and add buttons are present
    - the connection rows are visible
  - Mocks/fixtures:
    - a small sample connection list with at least one SQLite and one ODBC profile
  - Existing behavior to preserve:
    - the sidebar can be instantiated without a live manage window

## Implementation Instructions

1. Create the sidebar widget under the new Blueprint manage-connections module tree.
2. Reuse `AkhConnectionListRow` for the connection rows.
3. Preserve the current sidebar title and import/add button behavior.

## Acceptance Criteria

- [x] `AkhConnectionSidebar` exists as a Blueprint-backed widget.
- [x] The widget shows the `Connections` title and the import/add buttons.
- [x] The widget renders the saved connection rows using `AkhConnectionListRow`.
- [x] The widget can be instantiated in a GTK unit test.

## Out of Scope

- Do not wire the widget into the manage window yet.
- Do not change the manage-shell content area yet.
- Do not change the editor or display widgets.
- Do not create the shared action bar helper yet.

# Verification

Run these checks after implementing this ticket:

1. Run the focused sidebar tests:
   `cargo test manage_connections::sidebar -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
