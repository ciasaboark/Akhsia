# 19 Current Query Column Model

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/mod.rs`
- `src/state/query_table_column_matching.rs`

## Exact Changes

### `src/state/mod.rs`

- [x] Add `pub(crate) mod query_table_column_matching;`.

### `src/state/query_table_column_matching.rs`

- [x] Create this new file.
- [x] Add enum `ColumnValueTypeV1`.
- [x] Derive `Clone, Debug, PartialEq, Eq` for `ColumnValueTypeV1`.
- [x] Variants:
  - `Text`
  - `Number`
  - `Boolean`
  - `Date`
  - `Unknown`
- [x] Add a header comment explaining this is a coarse type used to avoid unsafe index-based column matches.
- [x] Add struct `CurrentQueryColumnV1`.
- [x] Derive `Clone, Debug, PartialEq, Eq` for `CurrentQueryColumnV1`.
- [x] Fields:
  - `pub(crate) source_id: Option<String>`
  - `pub(crate) name: String`
  - `pub(crate) index: usize`
  - `pub(crate) value_type: ColumnValueTypeV1`
- [x] Add a header comment explaining this describes one column currently returned by a query.
- [x] Add constructor:
  - signature: `pub(crate) fn new(source_id: Option<String>, name: String, index: usize, value_type: ColumnValueTypeV1) -> Self`
  - body assigns all fields directly.

## Test To Add

In `src/state/query_table_column_matching.rs`, add `#[cfg(test)] mod tests`.

Add test:

- test name: `current_query_column_new_preserves_identity_index_and_type`

Assertions:

- [x] Create column with source ID `"source-1"`, name `"amount"`, index `2`, type `ColumnValueTypeV1::Number`.
- [x] Assert every field matches those values.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
