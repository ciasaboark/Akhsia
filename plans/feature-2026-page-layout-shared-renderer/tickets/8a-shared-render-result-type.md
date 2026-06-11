# Ticket 027: Shared render result type

## Goal

Define the backend-neutral render-result type that represents one completed render target and stores the ordered draw operations that adapters will consume later.

## Scope

- Create `src/ui/workspace/page_layout/renderer/render_result.rs`.
- Define `PageRenderResultV1` in that file.
- Give `PageRenderResultV1` the following fields:
  - `page_target: PageRenderTargetV1`
  - `page_id: String`
  - `page_index: usize`
  - `page_role: PageRenderPageRoleV1`
  - `display_label: String`
  - `page_setup: PageSetupV1`
  - `page_bounds: RectV1`
  - `widget_count: usize`
  - `draw_operations: Vec<PageRenderDrawOperationV1>`
- Keep backend-specific output objects out of the base result type.
- Export the new module from `src/ui/workspace/page_layout/renderer/mod.rs`.

## Checklist

- [ ] Create the shared render-result module.
- [ ] Define `PageRenderResultV1` with the listed fields.
- [ ] Export the module from `renderer/mod.rs`.
- [ ] Add doc comments on the type and fields.
- [ ] Add unit tests for result identity and metadata.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_result.rs`
- Add these tests:
  - `page_render_result_carries_target_identity_and_label`
  - `page_render_result_carries_page_metadata_and_draw_operations_without_backend_objects`
  - `page_render_result_can_represent_a_single_page_target`
- Expected behavior:
  - the result identifies the exact page target that was rendered
  - the result keeps page metadata and ordered draw operations but not backend-specific output types
  - the result type is suitable for a single page target

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_result -- --nocapture`

## Commit

- Commit after the ticket passes verification.
