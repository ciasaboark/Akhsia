# 02 Query Table Column Reconciliation and Runtime Append

Expected end state: `cargo build` should pass. `cargo test` should pass.

This ticket defines how a query-table widget reuses existing stable columns
while appending newly discovered result columns to the far right.

## Files To Modify

- `src/state/query_table_column_matching.rs`
- `src/ui/workspace/page/layout_adapter.rs`
- `src/ui/workspace/page/editor.rs` if the editor needs the reconciled list
- `src/ui/workspace/page/widget_tree.rs` if the tree needs the reconciled list

## Exact Changes

- [x] Add a pure reconciliation helper for query-table columns.
  The helper must take:
  - the saved column list for one widget
  - the current query result column metadata
  - and return the final ordered column list for that widget
- [x] The reconciliation helper must keep all known stable columns first, in
  the exact order already recorded on the widget.
- [x] The reconciliation helper must append any current result columns that do
  not match a known stable column ID to the far right.
- [x] The appended unmatched columns must keep the SQL result order returned by
  the driver.
- [x] When a new column is appended, create the in-memory `QueryTableColumnV1`
  entry immediately so the editor can style it on the next refresh.
- [x] When a saved column still matches a current result column, keep the
  saved column’s existing style, visibility, width, and stable ID.
- [x] If a saved column no longer matches a current result column, leave it in
  the saved list so the widget can still preserve the user’s settings if the
  column comes back later.
- [x] Make sure the page-layout adapter threads the reconciled column list to
  the page editor and tree builder.
- [x] Do not add inspector controls in this ticket.

## Tests To Add

In `src/state/query_table_column_matching.rs`, add `#[cfg(test)] mod tests`.

### `reconcile_query_table_columns_keeps_saved_columns_first`

- [x] Build a saved widget column list with two known stable IDs.
- [x] Build current result metadata that contains those two columns plus one
  new column.
- [x] Reconcile the lists.
- [x] Assert the saved columns stay first and retain their relative order.

### `reconcile_query_table_columns_appends_unmatched_columns_in_result_order`

- [x] Build current result metadata with three columns where only the first is
  known.
- [x] Reconcile the lists.
- [x] Assert the two new columns are appended to the far right in the same
  order the driver returned them.

### `reconcile_query_table_columns_preserves_existing_styles_for_matched_columns`

- [x] Build a saved column with a custom header/body style and a custom width.
- [x] Reconcile it against current metadata that still matches the same
  stable ID.
- [x] Assert the custom styles and width are unchanged.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
