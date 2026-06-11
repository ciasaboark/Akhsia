# Ticket 009: Render context accessors

## Goal

Add the helper methods on `PageRenderContextV1` that later widget renderers will use to read the page label, query results, and shared report resources.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/render_context.rs`.
- Add these methods on `PageRenderContextV1`:
  - `display_label(&self) -> &str`
  - `page_role(&self) -> PageRenderPageRoleV1`
  - `page_setup(&self) -> &PageSetupV1`
  - `page_bounds(&self) -> &RectV1`
  - `report_title(&self) -> &str`
  - `report_file_path(&self) -> Option<&Path>`
  - `assets(&self) -> &ReportAssetsV1`
  - `attachments(&self) -> &ReportAttachmentsV1`
  - `query_result(&self, query_name: &str) -> Option<&QueryResult>`
- Keep the methods backend-neutral and avoid adding any draw logic.
- Keep the constructor from ticket 008 unchanged except for any method visibility needed by these accessors.

## Checklist

- [x] Add the accessor methods on `PageRenderContextV1`.
- [x] Keep the methods backend-neutral and read-only.
- [x] Add doc comments on the methods.
- [x] Add unit tests for the accessors.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_context.rs`
- Add these tests:
  - `page_render_context_display_label_and_role_accessors_return_the_requested_page_data`
  - `page_render_context_exposes_page_setup_bounds_title_and_report_file_path`
  - `page_render_context_returns_query_results_by_query_name`
  - `page_render_context_exposes_assets_and_attachments`
- Expected behavior:
  - the accessor methods return the copied page label and page role for the selected page
  - the accessor methods return the selected page setup, bounds, report title, and report file path
  - `query_result` returns the matching query result when the query name exists and `None` when it does not
  - `assets` and `attachments` return the shared report resources without cloning or backend conversion

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_context -- --nocapture`

## Commit

- Commit after the ticket passes verification.
