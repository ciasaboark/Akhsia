# 03 Query Table Tree Children and Selection Scopes

Expected end state: `cargo build` should pass. `cargo test` should pass.

This ticket makes query-table widgets show child rows in the layout tree and
gives those rows a scoped selection model.

## Files To Modify

- `src/ui/workspace/page/widget_tree.rs`
- `src/ui/workspace/page/selection.rs`
- `src/ui/workspace/page/editor.rs`

## Exact Changes

- [x] Make the widget tree show query-table child rows for:
  - each header cell
  - each data column
- [x] Label header-child rows as `Header: <header text> (<query result name>)`
  when the visible header differs from the underlying result name.
- [x] Label body-child rows as `Column: <header text> (<query result name>)`
  when the visible header differs from the underlying result name.
- [x] If the saved query-table widget has no columns yet, use the live query
  result metadata to synthesize the tree rows.
- [x] Add a stable selection model that keeps top-level widget selection
  separate from child-component selection.
- [x] A plain click on a top-level query-table widget must select the widget
  itself.
- [x] A plain click on a child row must select that child row within the
  active top-level widget.
- [x] Ctrl-click must toggle only items in the current scope.
- [x] Shift-click must select the range within the current scope only.
- [x] Clicking outside the widget must clear the active top-level widget and
  any child selections.
- [x] Do not add inspector controls in this ticket.

## Tests To Add

In `src/ui/workspace/page/widget_tree.rs`, add or update the existing tests.
In `src/ui/workspace/page/selection.rs`, add `#[cfg(test)] mod tests`.

### `widget_tree_includes_query_table_sub_components_as_nested_rows`

- [x] Build one query-table widget with two saved columns.
- [x] Expand the query-table row in the tree model.
- [x] Assert the tree contains header and body child rows for each saved
  column.

### `widget_tree_uses_live_query_result_names_for_empty_query_tables`

- [x] Build one query-table widget that has no saved columns yet.
- [x] Provide live query result names.
- [x] Assert the tree synthesizes child rows from the live column names.

### `selection_model_ctrl_click_toggles_individual_items`

- [x] Build a selection set with one selected widget.
- [x] Ctrl-click a second widget in the same scope.
- [x] Assert both are selected.
- [x] Ctrl-click the first widget again.
- [x] Assert only the second widget remains selected.

### `selection_model_shift_click_ranges_within_the_current_scope`

- [x] Build a mixed list of top-level widgets and query-table child rows.
- [x] Select one top-level widget.
- [x] Shift-click a later top-level widget.
- [x] Assert the selection includes the contiguous top-level range only.
- [x] Repeat with a query-table child selection and assert the range stays
  inside the same parent widget.

### `selection_model_clears_selection_when_clicking_outside`

- [x] Build a selection with one widget and one child component.
- [x] Simulate clicking outside the widget tree.
- [x] Assert both the widget selection and the child selection are cleared.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
