# Ticket 028: Render result helpers and aggregation

## Goal

Add the helpers that build render results from orchestration output and aggregate single-page results into a full-plan sequence without losing the recorded draw operations.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/render_result.rs`.
- Add a constructor named `PageRenderResultV1::from_context_and_draw_operations`.
- Add helper methods on `PageRenderResultV1` for:
  - `page_target()`
  - `display_label()`
  - `page_setup()`
  - `page_bounds()`
- Add a helper named `page_render_results_for_plan` that accepts a collection of page results and returns them in render order.
- Keep the helpers backend-neutral and reusable by the orchestration layer and adapters.

## Checklist

- [x] Add the render-result constructor.
- [x] Add the result accessors.
- [x] Add the aggregation helper.
- [x] Add doc comments on the helpers.
- [x] Add unit tests for construction, accessors, and aggregation.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_result.rs`
- Add these tests:
  - `page_render_result_from_context_and_draw_operations_copies_metadata`
  - `page_render_result_accessors_return_the_expected_target_and_bounds`
  - `page_render_results_for_plan_preserves_render_order`
- Expected behavior:
  - the constructor copies the metadata from the supplied context
  - the constructor preserves the recorded draw operations in order
  - the accessors return the stored target, label, setup, and bounds
  - the aggregation helper preserves the render order of single-page results

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_result -- --nocapture`

## Commit

- Commit after the ticket passes verification.
