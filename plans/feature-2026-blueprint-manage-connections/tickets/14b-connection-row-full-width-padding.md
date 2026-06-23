# Ticket: Make the connection list rows fill the sidebar width

Depends on: `tickets/13a-fix-manage-dialog-gtk-window-shell.md`

## Summary

The connection rows in the manage-connections sidebar currently look narrower than the available list width because the visual inset is applied through the inner row content margins instead of a dedicated padding container. That makes the selected background stop short of the full row width even though the text offset is already correct.

Update the row widget so the button itself fills the sidebar width and the visual inset is provided by an inner padding container. The row text should keep the same left/right indentation, but the selected background should extend all the way across the row.

## Current Behavior

`src/ui/blueprint/manage_connections/connection_list_row/connection_list_row.blp` sets the row button to `hexpand: true` and `halign: fill`, but the inner `row_content` box also carries the current top/bottom/start/end margins. In practice, the selected row background does not span the full sidebar width the way a proper list row should.

## Desired Behavior

Update the row widget so that:

- the outer `AkhConnectionListRow` button fills the full width of the sidebar list
- the text still appears with the same indentation as before
- the horizontal inset is provided by a dedicated inner padding container rather than by the content box itself
- the selected row styling still works exactly as before
- the row labels and selected-state behavior remain unchanged

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/connection_list_row/connection_list_row.blp`
  1. Add an inner padding container around the existing row content so the outer button can fill the sidebar width.
  2. Move the current top/bottom/start/end inset values from `row_content` to that new padding container.
  3. Keep the labels and selected styling unchanged.

- `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  1. Add a `row_padding: TemplateChild<gtk::Box>` field for the new padding container.
  2. Add a `row_padding()` accessor for the unit test.
  3. Update the row unit test to assert that the padding container provides the inset while the row content itself stays flush inside it.

### Types, Classes, and Functions

#### Update

- `AkhConnectionListRow` in `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  - Kind: struct
  - Current template children: `row_content`, `name_value`, `description_value`, `driver_value`
  - New template children: `row_padding`, `row_content`, `name_value`, `description_value`, `driver_value`
  - Required changes:
    1. Track the new padding container as a template child.
    2. Preserve the current label values and selected styling behavior.
    3. Keep the row click behavior unchanged.
  - Behavior to preserve:
    - clicking the row still selects the connection
    - the row still renders the name, description, and driver summary

- `AkhConnectionListRow::new` in `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  - Kind: function
  - Current signature: `pub(crate) fn new(profile: &ConnectionProfile, selected: bool) -> Self`
  - New signature: unchanged
  - Required changes:
    1. Keep constructing the row from the Blueprint template.
    2. Preserve the selected styling setup.
    3. Do not change the row's click semantics.
  - Behavior to preserve:
    - the sidebar can still build rows exactly as before

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  - Existing test name: `constructs_connection_list_row_with_selected_state_and_labels`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that the outer row still has the selected styling and the label values are unchanged.
    2. Assert that the new padding container owns the horizontal inset instead of the content box.
    3. Assert that the row button still fills the available width.
  - Expect:
    - the selection background spans the full row width
    - the label text stays indented the same amount as before
  - Existing behavior to preserve:
    - the row still shows the same connection summary text

## Implementation Instructions

1. In `src/ui/blueprint/manage_connections/connection_list_row/connection_list_row.blp`, add an explicit padding container inside the row button and move the existing inset values there.
2. Keep the inner `row_content` box flush inside the padding container so the text offset stays the same.
3. Update `src/ui/blueprint/manage_connections/connection_list_row/mod.rs` so the test can inspect the padding container.
4. Update the existing row unit test to prove the button fills the list width while the text inset remains unchanged.

## Acceptance Criteria

- [x] The row selection background fills the full width of the sidebar list.
- [x] The label text keeps the same inset as before.
- [x] The row widget still reports the same name, description, and driver labels.
- [x] The row unit test proves the padding container owns the inset.

## Out of Scope

- Do not change the row click behavior.
- Do not change the row label text.
- Do not change the selected-row CSS class.
- Do not change the sidebar selection model.
- Do not change any dialog footer actions.

# Verification

Run these checks after implementing this ticket:

1. Run the focused row test:
   `cargo test manage_connections::connection_list_row -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

3. Manually inspect the manage-connections sidebar:
   - Expect the selected row background to span the full list width.
   - Expect the text inset to remain visually similar to the current layout.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
