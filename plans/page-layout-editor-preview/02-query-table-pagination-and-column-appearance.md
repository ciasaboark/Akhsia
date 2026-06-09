# 02 Query Table Pagination and Column Appearance

Expected end state: `cargo build` should pass. The new tests in this file
should pass.

This ticket gives query tables the layout behavior needed for the print-first
renderer:

- header-cell styling
- body-column styling
- stable column identity
- column width changes that repaginate horizontally
- hidden columns that stay in the model but do not render

## Files To Modify

- `src/state/report_layout.rs`
- `src/ui/workspace/page/layout_adapter.rs`
- `src/ui/workspace/page/render_plan.rs` if a helper needs to read the new
  query-table fields

## Exact Changes

- [x] Extend `QueryTableColumnV1` so it can persist separate styles for header
  cells and body cells.
- [x] Store those style fields as `TableTextStylePreference` values so the
  saved report layout can reuse the same enable/disable plus text-style payload
  shape already used by the app settings model.
- [x] Use these exact field names on `QueryTableColumnV1`:
  - `header_style`
  - `body_style`
- [x] Use the existing `id` field as the stable identity for a saved column.
  Do not replace it with query text alone.
- [x] Preserve the existing `visible` field as the hide/show switch for a
  column.
- [x] Preserve the existing `width` field as the saved width used by the
  pagination solver.
- [x] Add a new helper type if needed for the saved header/body style payload,
  but keep the serialized column identity anchored on `id`.
- [x] Add a helper in `layout_adapter.rs` or `render_plan.rs` with this exact
  signature:
  - `pub(crate) fn paginate_query_table_columns(columns: &[QueryTableColumnV1], table_width_points: f64) -> Vec<Vec<&QueryTableColumnV1>>`
- [x] Add a helper that returns the current width consumption of a page slice
  so the planner can decide when the next visible column no longer fits.
- [x] The pagination helper must:
  - ignore columns where `visible == false`
  - keep visible columns in their existing order
  - pack columns left-to-right until the next column would exceed the table
    width
  - start a new page slice when the next visible column no longer fits
  - never resize a column beyond the table width
  - never split one column across two pages
  - leave a column on its current page until enough width opens for the entire
    column to move left
- [x] Add a helper that returns the actual column order for a particular page
  slice so the renderer and preview can both use the same result.
- [x] Keep the helper pure. Do not read or mutate GTK state in this ticket.

## Tests To Add

In `src/state/report_layout.rs` or a new test module next to the new helper,
add tests with these exact names:

### `paginate_query_table_columns_keeps_visible_columns_in_source_order`

- [x] Create a query table with three visible columns and one hidden column.
- [x] Call the pagination helper with a wide enough table width.
- [x] Assert the hidden column is absent from the returned slices.
- [x] Assert the visible columns appear in source order.

### `paginate_query_table_columns_moves_following_columns_to_the_next_page_when_space_runs_out`

- [x] Create a query table where the first two columns fit but the third does
  not.
- [x] Call the pagination helper.
- [x] Assert the first returned page slice contains the first two columns.
- [x] Assert the second returned page slice contains the third column.

### `paginate_query_table_columns_shifts_columns_left_when_width_is_reduced`

- [x] Create a query table where four columns fit across two page slices.
- [x] Reduce the width of the first column enough to free space.
- [x] Call the helper again.
- [x] Assert that the later columns move left only when the freed space can
  hold the whole column.
- [x] Assert no column is split across slices.

### `query_table_column_identity_survives_label_edits`

- [x] Create a saved column with a stable `id`.
- [x] Change only the user-visible label.
- [x] Assert the column `id` does not change.
- [x] Assert the width, visibility, and style payload remain attached to the
  same saved column.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
