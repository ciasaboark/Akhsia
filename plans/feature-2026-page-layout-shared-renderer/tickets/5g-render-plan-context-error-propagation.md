# Ticket 5g: Render-plan context error propagation

## Goal

Make the render-plan context enumeration surface lookup failures instead of silently skipping invalid targets.

## Scope

- Update `src/ui/workspace/page_layout/renderer/render_plan.rs`.
- Change `render_plan_contexts_in_render_order` so it returns `Result<Vec<PageRenderContextV1>, PageRenderError>`.
- Propagate the first context-resolution error returned by `render_plan_context_for_target`.
- Keep the ordering of valid contexts unchanged.
- Keep the helper backend-neutral and reusable by the orchestration and adapter layers.

## Checklist

- [ ] Change the context-enumeration helper to return a result.
- [ ] Propagate target-resolution errors instead of skipping them.
- [ ] Preserve the order of valid contexts.
- [ ] Add doc comments on the helper and error path.
- [ ] Add unit tests for success and failure cases.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_plan.rs`
- Add these tests:
  - `render_plan_contexts_in_render_order_returns_all_contexts_for_valid_targets`
  - `render_plan_contexts_in_render_order_returns_an_error_for_invalid_targets`
  - `render_plan_contexts_in_render_order_preserves_render_order`
- Expected behavior:
  - every valid target produces a context in the returned vector
  - invalid targets stop enumeration and return an error
  - the returned contexts keep the same render order as the plan

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_plan -- --nocapture`

## Commit

- Commit after the ticket passes verification.
