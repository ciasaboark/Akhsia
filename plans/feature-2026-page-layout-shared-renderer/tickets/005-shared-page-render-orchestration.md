# Ticket 005: Shared page render orchestration

## Goal

Add the top-level shared page renderer entry point that chooses the correct widget slice, orders widgets, and dispatches rendering through the shared contract.

## Scope

- Add a function named `render_page_layout_target` in `src/ui/workspace/page_layout/renderer/page_renderer.rs`.
- Make the renderer accept the render plan, a concrete page target, a registry that maps widget kinds to renderers implementing the shared widget contract, and a backend-neutral draw sink.
- Resolve the correct page slice before drawing widgets.
- Render widgets in stable z-order, using object ID as the tie-breaker when z-order matches.
- Pass the page render context and widget slice context to each widget renderer.
- Keep the orchestration layer backend-neutral so it does not emit PDF bytes or textures on its own.

## Checklist

- [ ] Add the shared page renderer entry point.
- [ ] Wire the renderer to the page target and slice contexts from earlier tickets.
- [ ] Add a registry or dispatch layer for widget renderers.
- [ ] Pass the backend-neutral draw sink through to each widget renderer.
- [ ] Keep widget ordering deterministic.
- [ ] Reject invalid page targets before rendering begins.
- [ ] Add doc comments on the orchestration helpers.
- [ ] Add unit tests for ordering, slice selection, and validation.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/page_renderer.rs`
- Add these tests:
  - `shared_page_renderer_renders_widgets_in_z_order`
  - `shared_page_renderer_selects_the_requested_page_slice`
  - `shared_page_renderer_rejects_invalid_page_targets`
- Expected behavior:
  - widgets render in deterministic z-order with object ID as the tie-breaker
  - the renderer selects the correct widget slice for the requested page target
  - invalid page targets never reach widget rendering

## Verification

- `cargo test ui::workspace::page_layout::renderer::page_renderer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
