# 04 Query Table Inspector Modes and Child Styling

Expected end state: this ticket may temporarily leave the tree non-compilable.
Do not expect a clean `cargo build` until the ticket is complete.

This ticket wires the right sidebar so it can show top-level query-table widget
properties and nested child-component properties in the four supported modes.

## Files To Modify

- `src/ui/workspace/page/details_panel.rs`
- `src/ui/workspace/page/editor.rs`
- `src/ui/workspace/page/geometry_controls.rs`
- `src/ui/workspace/page/widget_tree.rs`

## Exact Changes

- [x] Make the right sidebar switch between exactly four modes:
  1. one selected top-level widget
  2. multiple selected top-level widgets
  3. one selected child component
  4. multiple selected child components
- [x] When a query-table widget is selected as a whole, show the normal widget
  controls:
  - origin coordinates
  - width
  - height
  - origin point
  - borders
  - any existing widget-wide controls already used by other page widgets
- [x] When a query-table child component is selected, hide the normal widget
  controls and show the nested controls instead.
- [x] The nested child inspector must show:
  - font family
  - font size
  - bold
  - italic
  - underline
  - font color
  - background color
  - text alignment
  - a placeholder border control entry
- [x] For child selections, show a breadcrumb header in the inspector that
  reads `Query Table > Header Cell` or the matching child type.
- [x] Make the `Query Table` part of the breadcrumb a clickable link back to
  the parent widget selection.
- [x] Add a visible hidden-columns section to the widget-level inspector with
  controls to restore hidden columns to the far right of the table.
- [x] If the selected child components have different values for a shared
  property, show `varies`.
- [x] Changing a shared property in the inspector must update every selected
  child component that supports that property.
- [x] Keep the existing top-level widget inspector behavior for non-query-table
  widgets unchanged.

## Tests To Add

In `src/ui/workspace/page/editor.rs` or a nearby test module, add focused
tests for the inspector mode routing.

### `query_table_inspector_shows_widget_controls_for_top_level_selection`

- [x] Build a query-table widget selected as a whole.
- [x] Render the inspector.
- [x] Assert the normal widget controls are visible.

### `query_table_inspector_shows_child_controls_for_child_selection`

- [x] Build a query-table header cell selection.
- [x] Render the inspector.
- [x] Assert the nested child controls are visible and the normal widget
  controls are hidden.

### `query_table_hidden_columns_list_restores_columns_to_the_far_right`

- [x] Build a query-table widget with one hidden column.
- [x] Trigger the restore action.
- [x] Assert the column becomes visible and is appended to the far right.

## Checks

- [x] This ticket may leave the project temporarily non-compilable while the
  inspector wiring is in progress.
