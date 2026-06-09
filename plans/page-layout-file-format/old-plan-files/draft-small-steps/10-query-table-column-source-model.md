# 10-query-table-column-source-model: Expand query table column source metadata

Expected result: `cargo build` should pass after this task.

## Goal

Add the metadata fields needed to match saved query table columns against current query result columns.

## Target Files

- `src/state/report_layout.rs`

## Steps

- [ ] Add `QueryColumnSourceV1`.
- [ ] Include `original_name`, `last_seen_name`, `last_seen_index`, `last_seen_type`, `source_id`, and `expression_signature`.
- [ ] Expand `QueryTableColumnV1` to include `id`, `source`, `header_text`, `visible`, and `width`.
- [ ] Add a simple constructor for a visible column from current metadata if useful.
- [ ] Preserve serde compatibility where straightforward with `#[serde(default)]` on new optional/defaultable fields.
- [ ] Do not implement matching or refresh logic in this task.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add a serde round-trip test for a column with `header_text` and `visible: false`. The test is expected to pass.

