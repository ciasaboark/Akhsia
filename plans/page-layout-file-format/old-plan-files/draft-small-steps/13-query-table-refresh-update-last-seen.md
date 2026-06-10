# 13-query-table-refresh-update-last-seen: Update last-seen metadata after confident matches

Expected result: `cargo build` should pass after this task.

## Goal

Update only `last_seen_*` metadata for confidently matched saved columns.

## Target Files

- `src/state/query_table_column_matching.rs`

## Steps

- [ ] Extend the refresh function from task 12 to update matched columns.
- [ ] Update `source.last_seen_name`.
- [ ] Update `source.last_seen_index`.
- [ ] Update `source.last_seen_type`.
- [ ] Optionally update `source.source_id` or `source.expression_signature` only when current metadata supplies them.
- [ ] Do not change `source.original_name`.
- [ ] Do not change `id`, `header_text`, `visible`, `width`, styles, formats, or conditional formats.
- [ ] Do not modify unresolved columns.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add tests proving `header_text` survives refresh, `original_name` does not change after a rename match, and unresolved columns are unchanged. These tests are expected to pass.

