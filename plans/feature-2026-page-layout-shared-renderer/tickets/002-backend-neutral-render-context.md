# Ticket 002: Backend-neutral render context

## Goal

Define the shared page-render context that every widget renderer receives without exposing backend-specific details.

## Scope

- Add `PageRenderContextV1` in `src/ui/workspace/page_layout/renderer/render_context.rs`.
- Carry the page target, page setup, page bounds, report title, report file path, embedded assets, attachments, and live query results by query name.
- Add a constructor named `PageRenderContextV1::from_plan_page_target` that builds the context from `PageRenderPlanV1`, `PageRenderPageV1`, and `PageRenderTargetV1`.
- Add a method named `display_label` on `PageRenderContextV1` that returns the label the widgets should display for the current page target.
- Keep Cairo, pdf-writer, GTK, textures, and other backend-specific types out of the context.

## Checklist

- [ ] Add the shared render context type.
- [ ] Add the constructor from the render plan and derived page data.
- [ ] Add the page-label helper.
- [ ] Add doc comments on the new type and helpers.
- [ ] Add unit tests for context data and backend-neutrality.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_context.rs`
- Add these tests:
  - `page_render_context_copies_plan_level_data_for_the_requested_page`
  - `page_render_context_uses_the_page_setup_to_compute_page_bounds`
  - `page_render_context_is_constructible_without_backend_specific_dependencies`
- Expected behavior:
  - the context preserves the report title, assets, attachments, file path, and query results from the plan
  - the context includes the page setup and page bounds for the requested page
  - constructing the context only requires plan data and does not require any backend-specific rendering type

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_context -- --nocapture`

## Commit

- Commit after the ticket passes verification.
