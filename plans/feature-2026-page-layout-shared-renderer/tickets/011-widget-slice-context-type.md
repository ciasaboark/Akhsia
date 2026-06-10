# Ticket 011: Widget slice context type

## Goal

Create the backend-neutral widget slice context that describes which horizontal and vertical slice an overflow-aware widget is rendering.

## Scope

- Add `src/ui/workspace/page_layout/renderer/widget_slice_context.rs`.
- Define `PageRenderWidgetSliceContextV1` in that file.
- Give `PageRenderWidgetSliceContextV1` the following fields:
  - `page_target: PageRenderTargetV1`
  - `widget_object_id: String`
  - `column_slice_index: usize`
  - `column_slice_count: usize`
  - `row_slice_index: usize`
  - `row_slice_count: usize`
- Add a constructor named `PageRenderWidgetSliceContextV1::new` that accepts the same values and validates that:
  - the slice counts are at least `1`
  - the slice indexes are within range
- Add helper methods named `is_primary_column_slice`, `is_primary_row_slice`, `is_primary_slice`, `is_continuation_column_slice`, `is_continuation_row_slice`, and `is_continuation_slice`.
- Export the new module from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Keep the slice context independent of widget drawing logic.

## Checklist

- [ ] Create the new widget-slice-context module.
- [ ] Define `PageRenderWidgetSliceContextV1` with the listed fields.
- [ ] Add `PageRenderWidgetSliceContextV1::new`.
- [ ] Add the primary/continuation helper methods.
- [ ] Export the new module from `renderer/mod.rs`.
- [ ] Add doc comments on the type, constructor, and methods.
- [ ] Add unit tests for construction and helper behavior.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/widget_slice_context.rs`
- Add these tests:
  - `widget_slice_context_marks_primary_column_and_row_slices`
  - `widget_slice_context_tracks_column_and_row_slice_counts`
  - `widget_slice_context_rejects_out_of_range_slice_indexes`
- Expected behavior:
  - a slice with index `0` in both dimensions is treated as the primary slice
  - later column or row slices are treated as continuation slices
  - invalid slice indexes or zero slice counts return an error instead of building a context

## Verification

- `cargo test ui::workspace::page_layout::renderer::widget_slice_context -- --nocapture`

## Commit

- Commit after the ticket passes verification.
