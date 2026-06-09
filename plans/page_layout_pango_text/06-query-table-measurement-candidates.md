# 06 - Query Table Measurement Candidates

## Goal
Add a pure helper that gathers the header and visible cell strings that should be considered when measuring each query-table column.

## Files to Modify

- Update `src/ui/workspace/page_layout/common/query_table.rs`

## Implementation

Add this helper to `src/ui/workspace/page_layout/common/query_table.rs`:

- `pub(crate) fn query_table_column_text_candidates(columns: &[QueryTableColumnV1], rows: &[ResultRow]) -> Vec<Vec<String>>`

The helper should:

- return one candidate list per visible column, in visible column order
- include the column label as the first candidate for each column
- include every visible cell value that maps to that column
- skip hidden columns and unmapped cells

This ticket must not measure widths yet. It only gathers the strings that will be measured in the next ticket.

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/common/query_table.rs`:

- `query_table_column_text_candidates_returns_one_list_per_visible_column`
- `query_table_column_text_candidates_includes_headers_and_visible_cells`

The tests should verify:

- the helper returns exactly one candidate vector per visible column
- the header is always present as the first candidate
- hidden columns and unmapped cells are omitted

## Verification

Run:

- `cargo test ui::workspace::page_layout::common::query_table -- --nocapture`
- `cargo build`

## Completion Criteria

- Query-table column string candidates are gathered by a pure helper.
- The helper behavior is explicit and covered by tests.
