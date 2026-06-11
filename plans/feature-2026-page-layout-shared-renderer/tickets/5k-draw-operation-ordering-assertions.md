# Ticket 5k: Draw operation ordering assertions

## Goal

Strengthen the orchestration tests so they prove the shared renderer preserves the recorded draw-operation order, not just the count.

## Scope

- Update `src/ui/workspace/page_layout/renderer/page_renderer.rs`.
- Update the existing orchestration tests so they assert the full recorded draw-operation sequence, not only the length.
- Keep the `render_page_layout_target` aggregation behavior unchanged.
- Use the same recorded draw operations already emitted by the test widgets.
- Keep the tests focused on orchestration order and result aggregation.

## Checklist

- [ ] Update the draw-operation aggregation assertions to check operation sequence and contents.
- [ ] Preserve the existing z-order coverage.
- [ ] Preserve the existing result metadata coverage.
- [ ] Add doc comments on any helper added to compare operation sequences.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/page_renderer.rs`
- Update these tests:
  - `render_page_layout_target_collects_draw_operations_in_render_order`
  - `render_page_layout_target_includes_draw_operations_in_the_returned_result`
  - `render_page_layout_target_keeps_widget_count_and_operations_aligned`
- Expected behavior:
  - the tests assert the exact order of the recorded draw operations
  - the tests confirm the returned result contains the same ordered operations
  - a reordering regression would fail the test

## Verification

- `cargo test ui::workspace::page_layout::renderer::page_renderer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
