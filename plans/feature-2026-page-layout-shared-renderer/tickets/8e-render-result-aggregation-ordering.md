# Ticket 8e: Render-result aggregation ordering

## Goal

Turn `page_render_results_for_plan(...)` into a real ordering helper that normalizes a collection of shared render results into render order instead of acting as a plain pass-through wrapper.

## Scope

- Update `src/ui/workspace/page_layout/renderer/render_result.rs`.
- Change `page_render_results_for_plan(...)` so it normalizes the supplied results into render order using each result's page target.
- Sort by the same target ordering used elsewhere in the renderer:
  - first by `page_index`
  - then by `continuation_index`
- Keep each result's metadata, widget count, and `draw_operations` untouched.
- Do not change the canonical `PageRenderResultV1` fields.
- Keep the helper backend-neutral.
- Update the existing render-result tests in the same file so they prove the helper is doing ordering work instead of simply returning the input vector unchanged.

## Checklist

- [x] Update `page_render_results_for_plan(...)` so it returns results in render order.
- [x] Keep each result's metadata and draw operations intact while normalizing order.
- [x] Add a regression test that feeds out-of-order results into the helper.
- [x] Add a regression test that proves the helper preserves each result payload after normalization.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_result.rs`
- Add these tests:
  - `page_render_results_for_plan_normalizes_out_of_order_results_into_render_order`
  - `page_render_results_for_plan_preserves_each_result_payload_after_normalization`
- Expected behavior:
  - the helper returns results sorted into render order even when the input collection is out of order
  - the helper keeps the page metadata and draw operations attached to each original result
  - the helper no longer behaves like a plain identity wrapper

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_result -- --nocapture`

## Commit

- Commit after the ticket passes verification.
