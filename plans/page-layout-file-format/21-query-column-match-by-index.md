# 21 Query Column Match By Index

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/query_table_column_matching.rs`

## Exact Changes

- [x] In `match_query_column`, after source ID and name matching fail, add a last-seen-index fallback.
- [x] Use `column.last_seen_index`.
- [x] If `last_seen_index` is `None`, return `Missing`.
- [x] If `last_seen_index` is outside `current_columns`, return `Missing`.
- [x] If there is a current column at that index, return `Matched { current_index: current.index }` only when value types are compatible.
- [x] Add helper:
  - signature: `fn value_types_compatible(saved: Option<&ColumnValueTypeV1>, current: &ColumnValueTypeV1) -> bool`
- [x] For this task, the saved type is not yet stored on `QueryTableColumnV1`, so pass `None`.
- [x] Helper behavior:
  - `None` returns `true`.
  - `Some(ColumnValueTypeV1::Unknown)` returns `true`.
  - current `ColumnValueTypeV1::Unknown` returns `true`.
  - otherwise require exact equality.
- [x] Add inline comment explaining index matching is the weakest fallback and must stay conservative when type metadata exists later.

## Tests To Add

In `src/state/query_table_column_matching.rs` tests, add:

- test name: `match_query_column_uses_last_seen_index_when_identity_does_not_match`

Assertions:

- [x] Saved field column has name `"old_name"`, source ID `None`, and `last_seen_index = Some(2)`.
- [x] Current columns do not include `"old_name"`.
- [x] Current columns include an item with `index == 2`.
- [x] Assert match is `Matched { current_index: 2 }`.

Add test:

- test name: `match_query_column_returns_missing_when_last_seen_index_is_out_of_range`

Assertions:

- [x] Saved field column has `last_seen_index = Some(99)`.
- [x] Current columns length is less than 99.
- [x] Assert match is `Missing`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
