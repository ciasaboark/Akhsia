# Ticket: Move the sidebar import/add actions into the header row

Depends on: `tickets/13a-fix-manage-dialog-gtk-window-shell.md`

## Summary

The manage-connections sidebar currently places the `Connections` title on its own line and renders the import/add action bar underneath it. This makes the sidebar header feel taller than necessary and keeps the action buttons visually separated from the title they belong to.

Update the sidebar layout so the title and action buttons share one horizontal header row, with the import/add buttons pushed as far right as possible. The scrollable list of connections must remain below the header row and must keep its current behavior.

## Current Behavior

`src/ui/blueprint/manage_connections/sidebar/sidebar.blp` renders:

- a `Connections` title label
- a separate `action_bar_host` box below the title
- the scrollable list of connection rows below that

The import and add buttons are functional, but they are not aligned in the sidebar header.

## Desired Behavior

Update the sidebar so that:

- the `Connections` title stays at the top-left of the sidebar
- the import and add buttons appear on the same horizontal row as the title
- a flexible spacer pushes the buttons all the way to the right edge of the header row
- the scrollable connection list remains below the header row and keeps the same selection behavior
- the action bar widget itself is not rewritten; only its placement in the sidebar shell changes

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/sidebar/sidebar.blp`
  1. Replace the stacked `title_label` + `action_bar_host` layout with a single horizontal header row.
  2. Keep the `Connections` label on the left and place a flexible spacer between the label and the action bar host so the import/add buttons align to the right.
  3. Leave the `ScrolledWindow` and `list_box` layout unchanged below the header row.

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  1. Add a `header_row: TemplateChild<gtk::Box>` field for the new header container.
  2. Add a `header_row()` accessor that returns the header row for tests.
  3. Add or update test-accessor methods so the existing unit test can verify the action bar host and title label are siblings in the same header row.

### Types, Classes, and Functions

#### Update

- `AkhConnectionSidebar` in `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Kind: struct
  - Current template children: `title_label`, `action_bar_host`, `list_box`
  - New template children: `title_label`, `header_row`, `action_bar_host`, `list_box`
  - Required changes:
    1. Track the new header row container as a template child.
    2. Preserve the existing sidebar title, action bar widget, and row list behavior.
    3. Expose the header row to tests without changing runtime behavior.
  - Behavior to preserve:
    - import and add callbacks still fire exactly as before
    - the saved connection rows still rebuild exactly as before

- `AkhConnectionSidebar::new` in `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Kind: function
  - Current signature: `pub(crate) fn new(connection_profiles: &[ConnectionProfile], selected_connection_id: Option<u64>) -> Self`
  - New signature: unchanged
  - Required changes:
    1. Continue to build the sidebar from the Blueprint template.
    2. Preserve the action bar initialization and row rebuilding behavior.
    3. Do not change the selection callback contract.
  - Behavior to preserve:
    - the sidebar still initializes with the same rows and selection state

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Existing test name: `constructs_sidebar_with_connections_title_and_action_buttons`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that the `Connections` title label and the action bar host share the same horizontal header row.
    2. Assert that the title label appears before the action buttons and that the action bar host is positioned at the right side of the header row.
    3. Keep the existing callback and row-rendering assertions unchanged.
  - Expect:
    - the sidebar header places the title on the left and the buttons on the right
    - the scrollable list still renders below the header row
  - Existing behavior to preserve:
    - clicking import/add still triggers the connected callbacks
    - selection handling still works exactly as before

## Implementation Instructions

1. In `src/ui/blueprint/manage_connections/sidebar/sidebar.blp`, replace the stacked title/action-bar layout with a single header row that contains the title label, a spacer, and the action bar host.
2. Keep the scrollable connection list below the header row and do not change row rendering in this ticket.
3. Update `src/ui/blueprint/manage_connections/sidebar/mod.rs` so the test can inspect the header row arrangement.
4. Update the existing sidebar unit test to prove the header row is horizontal and right-aligns the action buttons.

## Acceptance Criteria

- [x] The sidebar header shows `Connections` on the left and the import/add buttons on the right.
- [x] The header row uses a flexible spacer so the buttons are pushed as far right as possible.
- [x] The scrollable connection list remains below the header row.
- [x] The existing sidebar tests still pass and now verify the header layout.

## Out of Scope

- Do not change the import button callback wiring.
- Do not change the add button callback wiring.
- Do not change the connection list rows in this ticket.
- Do not change the manage-dialog footer actions.
- Do not change any action bar button styling.

# Verification

Run these checks after implementing this ticket:

1. Run the focused sidebar test:
   `cargo test manage_connections::sidebar -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

3. Manually open the manage-connections window and inspect the sidebar:
   - Expect `Connections` to appear on the left of the sidebar header.
   - Expect the import and add buttons to appear on the far right of the same header row.
   - Expect the scrollable list of connections to remain below the header.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
