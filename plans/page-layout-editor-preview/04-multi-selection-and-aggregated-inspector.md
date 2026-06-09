# 04 Multi-Selection and Aggregated Inspector

Expected end state: `cargo build` should pass. The new tests in this file
should pass.

This ticket makes the right sidebar selection-aware. It must be able to show
and edit a set of selected widgets or widget sub-components, not just one
object at a time.

## Files To Modify

- `src/ui/workspace/page/editor.rs`
- `src/ui/workspace/page/details_panel.rs`
- `src/ui/workspace/page/widget_tree.rs`
- `src/ui/workspace/page/selection.rs` (new)

## Exact Changes

- [x] Create a new module file `src/ui/workspace/page/selection.rs`.
- [x] Add `mod selection;` near the other `mod ...;` declarations in
  `src/ui/workspace/page/mod.rs`.
- [x] Add a selection model that tracks:
  - the selected item IDs
  - the current selection scope
  - the selection anchor for shift-click range selection
- [x] Use these exact model names:
  - `SelectionTargetV1`
  - `SelectionScopeV1`
  - `SelectionStateV1`
- [x] `SelectionTargetV1` must distinguish top-level widget selection from
  sub-component selection.
- [x] The selection scope must distinguish:
  - top-level page widgets
  - query-table sub-components
  - any other sub-component groups the page editor supports later
- [x] Add ctrl-click behavior that toggles individual items in the selection
  set.
- [x] Add shift-click behavior that selects a contiguous range inside the
  current scope.
- [x] If the last selected item was a top-level widget, the shift-click range
  must stay inside top-level widgets.
- [x] If the last selected item was a sub-component, the shift-click range must
  stay inside the same sub-component scope.
- [x] Add an aggregated inspector model that can answer whether a property is:
  - present with one exact value
  - present with mixed values
  - not supported by all selected items
- [x] Use a `SelectionPropertyStateV1` or similarly named helper to represent
  the exact vs mixed vs unsupported property state in the inspector.
- [x] For mixed values, the inspector must show placeholder text instead of a
  single concrete value.
- [x] If the user types over a mixed-value field, apply the new value to every
  selected widget that supports the property.
- [x] Show only the properties that are supported by every selected item.
- [x] Keep the current single-widget controls working when exactly one item is
  selected.
- [x] Do not change the page object file format in this ticket.

## Tests To Add

In `src/ui/workspace/page/selection.rs`, add `#[cfg(test)] mod tests`.

Add test `selection_model_ctrl_click_toggles_individual_items`:

- [x] Build a selection set with one selected widget.
- [x] Ctrl-click a second widget.
- [x] Assert both are selected.
- [x] Ctrl-click the first widget again.
- [x] Assert only the second widget remains selected.

Add test `selection_model_shift_click_ranges_within_the_current_scope`:

- [x] Build a mixed list of top-level widgets and sub-components.
- [x] Select one top-level widget.
- [x] Shift-click a later top-level widget.
- [x] Assert the selection includes the contiguous top-level range only.
- [x] Repeat with a sub-component selection and assert the sub-component range
  stays scoped to sub-components.

Add test `aggregated_inspector_shows_mixed_value_placeholder_for_different_widths`:

- [x] Build two selected widgets with different widths.
- [x] Ask the aggregated inspector model for the width field.
- [x] Assert the result is marked as mixed.
- [x] Assert the displayed placeholder text is not the same as a concrete
  width value.

Add test `aggregated_inspector_applies_typed_value_to_every_selected_widget`:

- [x] Build two selected widgets that both support the same editable property.
- [x] Simulate typing a new value into the mixed-value placeholder field.
- [x] Assert the new value is applied to both widgets.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
