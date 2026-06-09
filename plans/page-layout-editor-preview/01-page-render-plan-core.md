# 01 Page Render Plan Core

Expected end state: `cargo build` should pass. The new tests in this file
should pass.

This ticket introduces the shared render-plan model that will later power both
the PDF renderer and the in-app preview. The local agent must not render GTK
widgets directly from page layout data in this ticket. It must build a pure
intermediate render plan that other modules can consume.

This ticket assumes the following decisions are already locked in:

- `pdf-writer` writes the exported PDF file.
- `pdfium-render` rasterizes the PDF for preview.
- Each widget owns its own horizontal continuation count.
- Query-table column identity starts as the query result field index plus field
  name.

## Files To Modify

- `src/ui/workspace/page/mod.rs`
- `src/ui/workspace/page/layout_adapter.rs`
- `src/ui/workspace/page/render_plan.rs` (new)
- `src/state/report_layout.rs` only if a tiny helper or re-export is needed
  for the new render-plan types

## Exact Changes

- [x] Create a new module file `src/ui/workspace/page/render_plan.rs`.
- [x] Add `mod render_plan;` near the other `mod ...;` declarations in
  `src/ui/workspace/page/mod.rs`.
- [x] Add a short module comment at the top of `render_plan.rs` explaining that
  the render plan is the shared print-oriented representation used by preview
  and export code.
- [x] Add these public or crate-visible types in `render_plan.rs`:
  - `pub(crate) struct PageRenderPlanV1`
  - `pub(crate) struct PageRenderPageV1`
  - `pub(crate) enum PageRenderPageRoleV1`
  - `pub(crate) struct PageRenderWidgetV1`
  - `pub(crate) enum PageRenderWidgetKindV1`
  - `pub(crate) struct PageRenderError`
- [x] Define `PageRenderPageRoleV1` with at least these variants:
  - `Primary`
  - `Continuation`
- [x] Define `PageRenderWidgetKindV1` with at least these variants:
  - `TextFrame`
  - `Line`
  - `ImageFrame`
  - `QueryTable`
- [x] Give `PageRenderPlanV1` a `pages: Vec<PageRenderPageV1>` field.
- [x] Give `PageRenderPageV1` fields for:
  - the source `page_id`
  - the zero-based `page_index`
  - the page role
  - the page title or label used by the editor/preview
  - the widgets assigned to that page
- [x] Give `PageRenderWidgetV1` fields for:
  - the source object id
  - the widget kind
  - the page-local render bounds
  - whether the widget is editable on this page
  - the original source object payload needed to render it later
- [x] Add widget-owned continuation fields named `page_count` and
  `page_index` so the widget can render itself as page 1 of N, page 2 of N,
  and so on.
- [x] Add a function with this exact signature:
  - `pub(crate) fn derive_page_render_plan(report_title: &str, page_layout: &PageLayoutV1, query_results: &[Option<&QueryResult>]) -> Result<PageRenderPlanV1, PageRenderError>`
- [x] The function must:
  - preserve the logical page order from `page_layout.page_definitions`
  - preserve page IDs and page setup values from the source layout
  - collect page objects in deterministic z-order
  - preserve object IDs and page IDs without inventing new identifiers
  - mark the leftmost page for each page set as `PageRenderPageRoleV1::Primary`
  - mark any extra pages for the same logical page set as `Continuation`
  - return an error instead of silently dropping objects that cannot be represented
- [x] Make sure the render plan can carry the widget-specific continuation page
  count needed by the right-side continuation copies.
- [x] Include the continuation count in the render context as `page_count`
  and the current continuation page as `page_index`.
- [x] Add a helper with this exact signature:
  - `pub(crate) fn render_plan_pages(plan: &PageRenderPlanV1) -> &[PageRenderPageV1]`
- [x] Add header comments on every new type and function.
- [x] Do not add actual drawing code in this ticket.
- [x] Do not add query-table column wrapping or page splitting in this ticket.
- [x] Do not change the `ReportLayoutV5` storage model in this ticket.

## Tests To Add

In `src/ui/workspace/page/render_plan.rs`, add `#[cfg(test)] mod tests`.

Add test `derive_page_render_plan_preserves_page_order_and_page_ids`:

- [x] Build a minimal `PageLayoutV1` with two page definitions in a known
  order.
- [x] Call `derive_page_render_plan(...)`.
- [x] Assert the returned plan has the same two page IDs in the same order.
- [x] Assert the first page is marked `Primary`.
- [x] Assert the second page is also present and retains its original page ID.

Add test `derive_page_render_plan_preserves_object_ids_and_z_order`:

- [x] Create one page definition with three page objects.
- [x] Give the objects out-of-order `z_index` values and deterministic IDs.
- [x] Call `derive_page_render_plan(...)`.
- [x] Assert the rendered page widgets are ordered by `z_index` and then by ID.
- [x] Assert each rendered widget still references the original source object ID.

Add test `render_plan_pages_returns_the_same_page_slice_order_every_time`:

- [x] Call `render_plan_pages` twice on the same plan value.
- [x] Assert both returned slices have the same length.
- [x] Assert the page IDs and page roles match between the two calls.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
