# Ticket 018: Shared page render orchestration entry point

## Goal

Add the shared page renderer entry point that coordinates one page target, the page context, the widget slice context, and the widget dispatch layer.

## Scope

- Create `src/ui/workspace/page_layout/renderer/page_renderer.rs`.
- Define a function named `render_page_layout_target` that accepts:
  - `&PageRenderPlanV1`
  - `&PageRenderTargetV1`
  - `&PageRenderableWidgetRegistryV1`
  - `&mut dyn PageRenderDrawSinkV1`
- Make the function resolve the page target, build the page context, resolve each widget slice context, and dispatch each widget through the registry.
- Make the function return `Result<PageRenderResultV1, PageRenderError>`.
- Export the new module from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Keep the function backend-neutral and avoid emitting PDF bytes or preview textures directly.

## Checklist

- [ ] Create the page-renderer module.
- [ ] Add the shared page-render-target entry point.
- [ ] Wire the entry point to the context and dispatch helpers from earlier tickets.
- [ ] Return a shared render result value.
- [ ] Export the module from `renderer/mod.rs`.
- [ ] Add doc comments on the entry point and helper types.
- [ ] Add unit tests for the entry point behavior.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/page_renderer.rs`
- Add these tests:
  - `render_page_layout_target_builds_contexts_and_dispatches_widgets`
  - `render_page_layout_target_returns_a_shared_render_result_for_one_page`
  - `render_page_layout_target_rejects_invalid_page_targets_before_dispatch`
- Expected behavior:
  - the entry point builds the page and slice contexts before dispatching widgets
  - the entry point returns a backend-neutral render result for the requested page target
  - invalid page targets fail before any widget renderer is called

## Verification

- `cargo test ui::workspace::page_layout::renderer::page_renderer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
