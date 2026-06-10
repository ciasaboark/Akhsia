# Ticket 008: Render context base type and constructor

## Goal

Create the backend-neutral render-context type that carries the stable page and report data every widget renderer will need.

## Scope

- Add `src/ui/workspace/page_layout/renderer/render_context.rs`.
- Define `PageRenderContextV1` in that file.
- Give `PageRenderContextV1` the following fields:
  - `page_target: PageRenderTargetV1`
  - `page_id: String`
  - `page_index: usize`
  - `page_role: PageRenderPageRoleV1`
  - `display_label: String`
  - `page_setup: PageSetupV1`
  - `page_bounds: RectV1`
  - `report_title: String`
  - `report_file_path: Option<PathBuf>`
  - `assets: ReportAssetsV1`
  - `attachments: ReportAttachmentsV1`
  - `query_results_by_query_name: HashMap<String, QueryResult>`
- Add a constructor named `PageRenderContextV1::from_plan_page_target` that accepts:
  - `&PageRenderPlanV1`
  - `&PageRenderPageV1`
  - `&PageRenderTargetV1`
- Make the constructor copy the page, report, asset, attachment, and query-result data out of the render plan.
- Compute `page_bounds` as the full physical page rectangle in points for the selected page.
- Add `pub(crate) mod render_context;` to `src/ui/workspace/page_layout/renderer/mod.rs`.
- Do not add accessor methods yet; that is the next ticket.

## Checklist

- [ ] Create the new render-context module.
- [ ] Define `PageRenderContextV1` with the listed fields.
- [ ] Add `PageRenderContextV1::from_plan_page_target`.
- [ ] Export the new module from `renderer/mod.rs`.
- [ ] Add doc comments on the type and constructor.
- [ ] Add unit tests for the type and constructor.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_context.rs`
- Add these tests:
  - `page_render_context_copies_plan_level_data_for_the_requested_page`
  - `page_render_context_uses_the_requested_page_setup_and_bounds`
  - `page_render_context_is_backend_neutral`
- Expected behavior:
  - the constructor copies the report title, file path, assets, attachments, and query results from the plan
  - the constructor copies the selected page ID, page index, page role, and page setup
  - the computed page bounds match the selected page setup and remain backend-neutral
  - the context type does not mention Cairo, PDF, GTK textures, or any other backend output type

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_context -- --nocapture`

## Commit

- Commit after the ticket passes verification.
