# Ticket 5f: Shared page render uses widget slice helper

## Goal

Make the shared page renderer resolve widget slice contexts through the shared helper instead of constructing a fixed single-slice context by hand.

## Scope

- Update `src/ui/workspace/page_layout/renderer/page_renderer.rs`.
- Make the internal widget-render helper call `page_render_widget_slice_context_for_widget` for every widget that is dispatched.
- Pass the derived `PageRenderPlanV1`, `PageRenderPageV1`, and `PageRenderWidgetV1` into the helper so it can resolve the correct slice context.
- Propagate the helper error instead of replacing it with a hard-coded slice context.
- Use the returned slice context for both simple widgets and overflow-aware widgets.
- Keep the slice-resolution logic backend-neutral and shared with the lookup layer.

## Checklist

- [ ] Call the shared widget-slice helper from the shared page renderer.
- [ ] Remove the hard-coded slice context construction from the renderer path.
- [ ] Propagate slice-resolution errors instead of hiding them.
- [ ] Use the resolved slice context for simple widgets and overflow-aware widgets.
- [ ] Add doc comments on the helper wiring.
- [ ] Add unit tests for simple-widget and overflow-widget slice resolution.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/page_renderer.rs`
- Add these tests:
  - `render_page_layout_target_uses_the_shared_widget_slice_helper_for_simple_widgets`
  - `render_page_layout_target_uses_the_shared_widget_slice_helper_for_query_tables`
  - `render_page_layout_target_rejects_invalid_widget_slice_contexts_before_dispatch`
- Expected behavior:
  - simple widgets receive the slice context produced by the shared helper
  - query-table widgets receive the helper-derived column and row slice indexes
  - invalid slice resolution fails before dispatch begins

## Verification

- `cargo test ui::workspace::page_layout::renderer::page_renderer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
