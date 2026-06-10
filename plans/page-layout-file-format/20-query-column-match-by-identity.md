# 20 Query Column Match By Identity

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/query_table_column_matching.rs`

## Exact Changes

- [x] Import `QueryColumnSourceV1` and `QueryTableColumnV1` from `super::report_layout`.
- [x] Add enum `QueryColumnMatchV1`.
- [x] Derive `Clone, Debug, PartialEq, Eq`.
- [x] Variants:
  - `Matched { current_index: usize }`
  - `Missing`
- [x] Add function:
  - signature: `pub(crate) fn match_query_column(column: &QueryTableColumnV1, current_columns: &[CurrentQueryColumnV1]) -> QueryColumnMatchV1`
- [x] Behavior for `QueryColumnSourceV1::Expression`:
  - Always return `QueryColumnMatchV1::Matched { current_index: 0 }`.
  - Add inline comment explaining expressions are report-defined and do not map to a query result column.
- [x] Behavior for `QueryColumnSourceV1::Field` with `source_id: Some(id)`:
  - Find the first current column whose `source_id.as_deref() == Some(id.as_str())`.
  - If found, return `Matched { current_index: current.index }`.
  - If not found, continue to `last_seen_name`.
- [x] `last_seen_name` behavior:
  - If `column.last_seen_name` is `Some`, find the first current column whose `name` equals it.
  - If found, return `Matched { current_index: current.index }`.
  - If not found, continue to `original_name`.
- [x] `original_name` behavior:
  - If `column.original_name` is `Some`, find the first current column whose `name` equals it.
  - If found, return `Matched { current_index: current.index }`.
  - If not found, continue to current field name.
- [x] Current field name behavior:
  - Find first current column whose `name == field name`.
  - If found, return `Matched { current_index: current.index }`.
  - If not found, return `Missing`.
- [x] Do not use `last_seen_index` in this task.

## Tests To Add

In `src/state/query_table_column_matching.rs` tests, add:

- test name: `match_query_column_prefers_source_id_over_name`

Assertions:

- [x] Saved column source is `Field { source_id: Some("stable-id"), name: "amount" }`.
- [x] Current columns include one with same name but different source ID at index `1`.
- [x] Current columns include one with source ID `"stable-id"` and different name at index `4`.
- [x] Assert match is `Matched { current_index: 4 }`.

Add test:

- test name: `match_query_column_uses_name_when_source_id_is_missing`

Assertions:

- [x] Saved column source is `Field { source_id: None, name: "amount" }`.
- [x] Current columns include name `"amount"` at index `3`.
- [x] Assert match is `Matched { current_index: 3 }`.

Add test:

- test name: `match_query_column_uses_last_seen_name_before_original_name`

Assertions:

- [x] Saved field column has current source name `"current_name"`.
- [x] Set `last_seen_name = Some("last_name")`.
- [x] Set `original_name = Some("original_name")`.
- [x] Current columns contain `"original_name"` at index `1` and `"last_name"` at index `5`.
- [x] Assert match is `Matched { current_index: 5 }`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
