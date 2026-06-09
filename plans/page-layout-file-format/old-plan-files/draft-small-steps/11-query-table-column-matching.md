# 11-query-table-column-matching: Match saved table columns to current result metadata

Expected result: `cargo build` should pass after this task.

## Goal

Implement pure matching for one saved query table column against current result metadata.

## Target Files

- New file: `src/state/query_table_column_matching.rs`
- `src/state/mod.rs`

## Steps

- [ ] Define `CurrentQueryColumnV1` with name, index, optional source ID, optional expression signature, and optional value type.
- [ ] Define a result enum or struct that can represent matched current index or unresolved.
- [ ] Implement matching priority:
  1. `source_id`, if both sides provide one.
  2. `last_seen_name`.
  3. `original_name`.
  4. `expression_signature`.
  5. `last_seen_index`, only if the value type appears compatible.
  6. Otherwise unresolved.
- [ ] Keep the function pure. Do not mutate the saved column.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add tests for name match, source ID beating name match, and unsafe index-only match returning unresolved. These tests are expected to pass.

