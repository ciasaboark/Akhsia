# Ticket 012: Query-table slice resolution helpers

## Goal

Add the query-table helpers that resolve the active horizontal and vertical slices for one renderable page slice.

## Scope

- Extend `src/ui/workspace/page_layout/common/query_table.rs`.
- Add a new borrowed data structure named `QueryTableSliceContextV1<'a>` with these fields:
  - `column_slice_index: usize`
  - `column_slice_count: usize`
  - `row_slice_index: usize`
  - `row_slice_count: usize`
  - `columns: Vec<&'a QueryTableColumnV1>`
  - `rows: Vec<&'a ResultRow>`
- Add a helper named `query_table_slice_context_for_page_index` that accepts:
  - the query-table columns
  - the query-table rows
  - the table width in points
  - the table height in points
  - the zero-based derived page index
- Make the helper resolve the column and row slice indexes using the existing pagination helpers.
- Make the helper return `None` when the requested page index is outside the available horizontal/vertical slice range.
- Keep the existing pagination helpers available for callers that only need one dimension.

## Checklist

- [x] Add the new query-table slice context type.
- [x] Add the helper that resolves one page index to one column/row slice pair.
- [x] Keep the existing one-dimensional pagination helpers intact.
- [x] Add doc comments on the new type and helper.
- [x] Add unit tests for slice resolution and rejection behavior.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/common/query_table.rs`
- Add these tests:
  - `query_table_slice_context_for_page_index_resolves_column_and_row_slices`
  - `query_table_slice_context_for_page_index_reports_the_column_and_row_slice_counts`
  - `query_table_slice_context_for_page_index_returns_none_for_out_of_range_page_indexes`
- Expected behavior:
  - the helper maps a valid page index to the correct column slice index and row slice index
  - the helper reports the total number of column and row slices for the table
  - the helper returns `None` when the page index exceeds the available slice combinations

## Verification

- `cargo test ui::workspace::page_layout::common::query_table -- --nocapture`

## Commit

- Commit after the ticket passes verification.
