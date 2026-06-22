# Ticket: Show the delete action as a labeled destructive button

Depends on: `tickets/13a-fix-manage-dialog-gtk-window-shell.md`

## Summary

The manage-connections footer currently renders the delete action as an icon-only flat button. On the current theme, the trash icon is too easy to miss until the button is hovered, which makes the destructive action harder to notice than the other footer actions.

Update the delete action so it is rendered as a visible labeled button with both an icon and the text `Delete`, and style it with GTK's destructive action style class. The edit, clone, and export buttons should remain icon-only.

## Current Behavior

`src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs` builds the delete button with `build_icon_button("user-trash-symbolic", "Delete connection")` and then adds the `destructive-action` CSS class. The result is still essentially an icon-only button, and the delete action is not visually obvious unless the user hovers around the footer area.

## Desired Behavior

Update the manage-dialog footer so that:

- the delete action displays a trash icon and the text `Delete`
- the button uses GTK's `destructive-action` CSS class
- the delete button remains in the same footer position relative to the edit and clone actions
- the delete callback wiring remains unchanged
- the edit, clone, and export buttons stay icon-only

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  1. Replace the delete button's icon-only helper with a new helper that builds a labeled icon+text button.
  2. Keep the delete button callback wiring and footer placement unchanged.
  3. Update the manage-dialog test to inspect the delete button child hierarchy and confirm that the label text is `Delete`.

### Types, Classes, and Functions

#### Update

- `build_icon_button` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: function
  - Current signature: `fn build_icon_button(icon_name: &str, tooltip: &str) -> gtk::Button`
  - New signature: unchanged
  - Required changes:
    1. Keep the existing icon-only helper for the export, clone, and edit buttons.
    2. Do not change the helper's behavior for those existing uses.
    3. Leave the helper available for icon-only buttons only.
  - Behavior to preserve:
    - the edit, clone, and export buttons remain icon-only

#### Create

- `build_destructive_icon_text_button` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: function
  - Signature: `fn build_destructive_icon_text_button(icon_name: &str, label: &str, tooltip: &str) -> gtk::Button`
  - Visibility/export: private
  - Inputs:
    - `icon_name`: the symbolic icon name to show on the left side of the button
    - `label`: the visible text label to show next to the icon
    - `tooltip`: the tooltip text to keep for accessibility and hover help
  - Output/return value:
    - a `gtk::Button` containing a horizontal box with the icon and label
  - Behavior:
    - use a horizontal child container so the icon appears before the text
    - apply the `destructive-action` CSS class to the button
    - keep the button focusable and clickable like the existing footer buttons
  - Errors/exceptions:
    - must not throw
  - Usage:
    - use this helper only for the delete action button

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Existing test name: `constructs_manage_dialog_with_split_view_sidebar_and_content_area`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that the delete button has the `destructive-action` CSS class.
    2. Assert that the delete button child contains a trash icon and a `Delete` label.
    3. Keep the existing import/add/edit/clone/export callback assertions unchanged.
  - Expect:
    - the delete action is visibly labeled
    - the delete action still forwards its callback when clicked
  - Existing behavior to preserve:
    - the footer still exposes the edit, clone, delete, and export actions in the same order

## Implementation Instructions

1. In `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`, add a dedicated helper for the delete button that renders an icon plus a `Delete` text label.
2. Keep the other footer buttons icon-only and leave their helper unchanged.
3. Add the `destructive-action` CSS class to the delete button.
4. Update the existing manage-dialog unit test so it inspects the delete button widget tree instead of only checking callback counts.

## Acceptance Criteria

- [ ] The delete action shows both the trash icon and the text `Delete`.
- [ ] The delete button uses GTK's `destructive-action` style class.
- [ ] The delete callback wiring still works.
- [ ] The edit, clone, and export footer buttons remain icon-only.

## Out of Scope

- Do not change the edit button presentation.
- Do not change the clone button presentation.
- Do not change the export button presentation.
- Do not change the footer ordering.
- Do not change the delete callback contract.

# Verification

Run these checks after implementing this ticket:

1. Run the focused manage-dialog test:
   `cargo test manage_connections::manage_connection_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

3. Manually inspect the manage-dialog footer:
   - Expect the delete action to show the trash icon and the `Delete` label.
   - Expect the button to read as destructive rather than icon-only.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
