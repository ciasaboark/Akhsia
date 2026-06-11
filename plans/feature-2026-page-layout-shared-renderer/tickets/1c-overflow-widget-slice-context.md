# Ticket 003: Overflow widget slice context

## Goal

Define the slice context used by widgets that span more than one page target, especially query tables.

## Scope

- Add `PageRenderWidgetSliceContextV1` in `src/ui/workspace/page_layout/renderer/widget_slice_context.rs`.
- Carry the page target, the widget object ID, the slice index, the total slice count, and the page role for the current render.
- Add a constructor named `PageRenderWidgetSliceContextV1::new` that builds the slice context from the page target and the widget slice count.
- Add helper methods named `is_primary_slice` and `is_continuation_slice` that tell widgets whether the current slice is the primary slice or a continuation slice.
- Make the slice context explicit enough that query-table rendering does not need to guess which continuation slice it is drawing.
- Keep the slice context backend-neutral and independent of preview/PDF output mechanics.

## Checklist

- [x] Add the overflow-widget slice context type.
- [x] Add helpers for primary and continuation slices.
- [x] Add validation for out-of-range slice indexes.
- [x] Add doc comments on the new type and helpers.
- [x] Add unit tests for slice context behavior.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/widget_slice_context.rs`
- Add these tests:
  - `widget_slice_context_marks_primary_and_continuation_slices`
  - `widget_slice_context_tracks_total_slice_count`
  - `widget_slice_context_rejects_slice_indexes_past_the_end`
- Expected behavior:
  - the first slice is marked as the primary render for the page target
  - later slices are marked as continuations for the same logical page
  - the context reports the total number of slices so widgets can make stable decisions
  - invalid slice indexes are rejected before rendering begins
  - `is_primary_slice()` returns `true` only for slice index `0`, and `is_continuation_slice()` returns `true` only for later slices

## Verification

- `cargo test ui::workspace::page_layout::renderer::widget_slice_context -- --nocapture`

## Commit

- Commit after the ticket passes verification.
