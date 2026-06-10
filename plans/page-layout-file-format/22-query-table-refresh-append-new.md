# 22 Query Table Refresh Append New

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/query_table_column_matching.rs`

## Exact Changes

- [x] Add function:
  - signature: `pub(crate) fn refresh_query_table_columns(saved_columns: &mut Vec<QueryTableColumnV1>, current_columns: &[CurrentQueryColumnV1])`
- [x] For this task, implement only append-new-column behavior.
- [x] For every current column:
  - call `match_query_column` against each saved column.
  - if no saved column matches the current column index, append a new `QueryTableColumnV1`.
- [x] New column values:
  - `id: current.name.clone()`
  - `source: QueryColumnSourceV1::Field { source_id: current.source_id.clone(), name: current.name.clone() }`
  - `label: current.name.clone()`
  - `visible: true`
  - `last_seen_index: Some(current.index)`
  - preserve defaults for any other fields required by the struct.
- [x] Do not remove saved columns in this task.
- [x] Do not reorder saved columns in this task.

## Test To Add

In `src/state/query_table_column_matching.rs` tests, add:

- test name: `refresh_query_table_columns_appends_new_current_columns_after_saved_columns`

Test body requirements:

- [x] Start with one saved column for `"amount"`.
- [x] Current columns contain `"amount"` at index `0` and `"tax"` at index `1`.
- [x] Call `refresh_query_table_columns`.
- [x] Assert saved column length is `2`.
- [x] Assert first column label is still `"amount"`.
- [x] Assert second column label is `"tax"`.
- [x] Assert second column visible is `true`.
- [x] Assert second column `last_seen_index == Some(1)`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
