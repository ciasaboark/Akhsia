# 23 Query Table Refresh Update Last Seen

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/query_table_column_matching.rs`

## Exact Changes

- [x] Update `refresh_query_table_columns`.
- [x] Before appending new columns, update every saved column that matches a current column.
- [x] For each saved column:
  - call `match_query_column`.
  - if matched, set `saved_column.last_seen_index = Some(current_index)`.
- [x] Do not change saved column `id`.
- [x] Do not change saved column `label`.
- [x] Do not change saved column `visible`.
- [x] Do not remove missing saved columns.
- [x] Keep append-new behavior from the previous task.

## Test To Add

In `src/state/query_table_column_matching.rs` tests, add:

- test name: `refresh_query_table_columns_updates_last_seen_index_without_renaming_saved_column`

Test body requirements:

- [x] Saved column has source ID `"stable-id"`, name `"old_amount"`, label `"Amount $"`, visible `false`, and `last_seen_index = Some(8)`.
- [x] Current column has same source ID `"stable-id"`, name `"new_amount"`, and index `2`.
- [x] Call `refresh_query_table_columns`.
- [x] Assert saved column length remains `1`.
- [x] Assert saved column label is still `"Amount $"`.
- [x] Assert saved column visible is still `false`.
- [x] Assert saved column `last_seen_index == Some(2)`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
