# 05 Query Table Preview and PDF Pagination

Expected end state: this ticket now builds and tests cleanly.

This ticket adds the preview/PDF behavior for query tables:

- horizontal continuation pages for wide tables
- vertical continuation pages for long tables
- shared pagination behavior between preview and PDF export

## Files To Modify

- `src/ui/workspace/page/render_plan.rs`
- `src/ui/workspace/page/preview_renderer.rs`
- `src/export/pdf.rs`
- `src/ui/workspace/page/editor.rs` if the editor preview needs the same page
  slicing helpers

## Exact Changes

- [x] Keep stable query-table columns left-most in the page render plan.
- [x] Append any unmatched columns to the far right in SQL result order.
- [x] Paginate rows downward when a query-table result set is taller than a
  single page.
- [x] Paginate columns horizontally when the table is wider than a single
  page.
- [x] Reuse the same page-slice helper in the preview renderer and the PDF
  exporter.
- [x] Do not split a single row across two vertical pages.
- [x] Do not split a single column across two horizontal slices.
- [x] Keep the editor preview and the PDF export consistent with each other.
- [x] Do not change the inspector UI in this ticket.

## Tests To Add

In `src/ui/workspace/page/render_plan.rs`, `src/ui/workspace/page/preview_renderer.rs`,
or `src/export/pdf.rs`, add the tests named below.

### `paginate_query_table_rows_creates_additional_pages_when_row_count_exceeds_available_height`

- [x] Build a query-table render plan with enough rows to overflow vertically.
- [x] Derive the pages.
- [x] Assert the result contains additional pages below the first page.

### `paginate_query_table_columns_keeps_stable_columns_before_new_columns`

- [x] Build a query-table render plan with recorded stable columns plus one
  new column.
- [x] Derive the pages.
- [x] Assert the stable columns are rendered first and the new column is
  appended to the far right.

### `preview_and_pdf_use_the_same_query_table_page_slices`

- [x] Render the same query-table layout through preview and PDF helpers.
- [x] Assert both paths use the same horizontal and vertical page slices.

## Checks

- [x] This ticket may leave the project temporarily non-compilable while the
  preview and PDF plumbing is in flight.
