# Ticket 010: Render-plan context helper

## Goal

Add the render-plan helper that returns a fully built `PageRenderContextV1` for a requested page target.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/render_plan.rs`.
- Add a helper function named `render_plan_context_for_target` that accepts:
  - `&PageRenderPlanV1`
  - `&PageRenderTargetV1`
- Make the helper resolve the matching derived page from the plan and then build `PageRenderContextV1` for that page target.
- Add a second helper named `render_plan_contexts_in_render_order` that returns all derived `PageRenderContextV1` values in the same order as the render plan pages.
- Reuse the constructor from ticket 008 instead of rebuilding the context fields by hand.
- Return `PageRenderError` when the requested target does not exist in the plan.

## Checklist

- [ ] Add the helper that resolves one requested target to one render context.
- [ ] Add the helper that returns all render contexts in render order.
- [ ] Reuse the constructor from ticket 008.
- [ ] Return a render-plan error when the requested target is invalid.
- [ ] Add doc comments on the helpers.
- [ ] Add unit tests for the helper behavior.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_plan.rs`
- Add these tests:
  - `render_plan_context_for_target_builds_context_for_primary_pages`
  - `render_plan_context_for_target_builds_context_for_continuation_pages`
  - `render_plan_contexts_in_render_order_match_the_derived_page_order`
  - `render_plan_context_for_target_rejects_invalid_page_targets`
- Expected behavior:
  - the helper builds a context for the requested primary page
  - the helper builds a context for a continuation page target like `1A`
  - the helper that returns all contexts preserves the derived page order
  - invalid page targets return a render-plan error before any later widget rendering work

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_plan -- --nocapture`

## Commit

- Commit after the ticket passes verification.
