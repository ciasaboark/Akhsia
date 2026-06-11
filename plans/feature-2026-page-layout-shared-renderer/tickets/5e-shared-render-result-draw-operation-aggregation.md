# Ticket 5e: Shared render result draw-operation aggregation

## Goal

Make the shared page renderer collect the recorded draw operations into the returned render result so the later PDF and preview adapters can consume them directly.

## Scope

- Update `src/ui/workspace/page_layout/renderer/page_renderer.rs`.
- Make `render_page_layout_target` create a recording draw sink, render the requested page into that sink, and copy the recorded abstract draw operations into the returned `PageRenderResultV1`.
- Keep the draw operations in the same order they were emitted by the widget renderers.
- Keep the result metadata aligned with the page target that was actually rendered.
- Return the populated render result even when the adapter work has not started yet.
- Keep the aggregation logic backend-neutral.

## Checklist

- [ ] Record draw operations while rendering the requested page target.
- [ ] Copy the recorded operations into the returned render result.
- [ ] Preserve draw-operation ordering.
- [ ] Keep the returned result metadata aligned with the rendered page target.
- [ ] Add doc comments on the result aggregation logic.
- [ ] Add unit tests for draw-operation collection and ordering.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/page_renderer.rs`
- Add these tests:
  - `render_page_layout_target_collects_draw_operations_in_render_order`
  - `render_page_layout_target_includes_draw_operations_in_the_returned_result`
  - `render_page_layout_target_keeps_widget_count_and_operations_aligned`
- Expected behavior:
  - the returned result contains the operations emitted while rendering the page
  - the operations are preserved in the same order they were recorded
  - invalid targets still fail before any operations are recorded

## Verification

- `cargo test ui::workspace::page_layout::renderer::page_renderer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
