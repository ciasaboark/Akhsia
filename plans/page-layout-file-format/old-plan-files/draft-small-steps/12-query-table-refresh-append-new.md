# 12-query-table-refresh-append-new: Refresh query table columns while preserving order

Expected result: `cargo build` should pass after this task.

## Goal

Append newly discovered result columns without disturbing saved customized column order.

## Target Files

- `src/state/query_table_column_matching.rs`
- `src/state/report_layout.rs` only if a tiny constructor is missing

## Steps

- [ ] Add a pure refresh function that accepts saved columns, current result columns, and an ID factory closure.
- [ ] Reuse the matching helper from task 11.
- [ ] Preserve all existing saved columns in their current order.
- [ ] Do not delete unresolved or missing saved columns.
- [ ] For each unmatched current column, append a new `QueryTableColumnV1`.
- [ ] New columns should set original name, last-seen name, last-seen index, and last-seen type from current metadata.
- [ ] Hidden columns must remain present and hidden.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add the order test: saved `C, A`; current `A, B, C, D`; refreshed `C, A, B, D`. Add tests for hidden and missing columns remaining present. These tests are expected to pass.

