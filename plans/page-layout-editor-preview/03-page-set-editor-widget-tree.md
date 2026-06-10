# 03 Page Set Editor Widget Tree

Expected end state: `cargo build` should pass. The new tests in this file
should pass.

This ticket adds the left sidebar tree for the page set editor window only.
The tree shows top-level widgets and any widget sub-components that can be
selected directly.
For the first implementation, use the deprecated `GtkTreeView` API. If GTK5
compatibility becomes important later, this can be replaced with a newer tree
model/view stack.
The left sidebar should be styled like the right inspector sidebar, with a
clear separator from the center canvas and similar pane framing.

## Files To Modify

- `src/ui/workspace/page/mod.rs`
- `src/ui/workspace/page/editor.rs`
- `src/ui/workspace/page/details_panel.rs`
- `src/ui/workspace/page/page_sets.rs` only if the page-set editor needs a
  small coordination helper
- `src/ui/workspace/page/widget_tree.rs` (new)
- left-sidebar styling helpers if needed to keep the tree pane visually aligned
  with the right inspector pane

## Exact Changes

- [x] Create a new module file `src/ui/workspace/page/widget_tree.rs`.
- [x] Add `mod widget_tree;` near the other `mod ...;` declarations in
  `src/ui/workspace/page/mod.rs`.
- [x] Change the page set editor root layout from a two-pane layout to a
  three-pane layout:
  - left sidebar tree
  - center page editor canvas
  - right inspector sidebar
- [x] Add a new `build_widget_tree_sidebar(...)` function in
  `widget_tree.rs`.
- [x] Use a classic tree layout for the component list so parent/child
  relationships are visually obvious.
- [x] Render expand/collapse affordances in the traditional tree style using
  the available tree-view controls.
- [x] Leave a blank spacer where a row has no children so the tree keeps a
  consistent indentation grid.
- [x] Add a single-line header for the widget tree pane that reads `Page
  Components` and places the move controls on the right.
- [x] Use chevron-up and chevron-down icons for the move controls instead of
  text buttons.
- [x] Disable the move controls when no item is selected or when multiple items
  are selected.
- [x] Add a `SelectableNodeV1` type that can represent one widget row or one
  selectable child row in the tree.
- [x] Add a `TreeRowKindV1` type that can distinguish:
  - top-level widget rows
  - query-table header rows
  - query-table body-column rows
  - expand/collapse controls for widgets with children
- [x] The widget tree must list page objects in descending z-index order.
- [x] Higher z-index widgets must appear higher in the tree.
- [x] Add stable tree row identifiers so top-level widgets and sub-components
  can be selected independently.
- [x] The tree must render query table children as nested rows when a query
  table exposes sub-components.
- [x] Use the actual header text for header rows when available.
- [x] If a header text is empty, render a deterministic placeholder label
  instead of a blank row.
- [x] Render the tree rows with indentation that clearly shows parent/child
  relationships.
- [x] Add breadcrumbs or a header row for the widget tree pane if needed, but
  keep this ticket focused on the tree itself and not the inspector behavior.
- [x] Add selection events for:
  - top-level widget click
  - sub-component click
  - expand/collapse toggle for widgets with children
- [x] The widget tree selection callbacks must emit a `SelectionTargetV1`
  value that includes the selected widget id and, when applicable, the selected
  sub-component id.
- [x] Keep this ticket focused on the tree structure and selection ids. Do not
  implement multi-select aggregation here.

## Tests To Add

In `src/ui/workspace/page/widget_tree.rs`, add `#[cfg(test)] mod tests`.

Add test `widget_tree_orders_top_level_widgets_by_descending_z_index_then_id`:

- [x] Build a page set containing three top-level objects with distinct
  `z_index` values.
- [x] Give two objects the same `z_index` but different IDs.
- [x] Build the widget tree entries.
- [x] Assert the highest z-index row appears first.
- [x] Assert the tie is resolved by stable ID order.

Add test `widget_tree_includes_query_table_sub_components_as_nested_rows`:

- [x] Create a query table object that exposes at least two headers and two
  body columns.
- [x] Build the widget tree entries.
- [x] Assert the query table appears as a top-level row.
- [x] Assert the header rows appear as nested rows.
- [x] Assert the column rows appear as nested rows.

Add test `widget_tree_uses_placeholder_text_when_a_header_label_is_empty`:

- [x] Create a query table with one empty header label.
- [x] Build the widget tree entries.
- [x] Assert the rendered label is not empty.
- [x] Assert the placeholder is deterministic and clearly identifies the
  missing header text.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
