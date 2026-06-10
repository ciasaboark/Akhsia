# 01 Query Table Column Identity and Runtime Metadata

Expected end state: `cargo build` should pass. `cargo test` should pass.

This ticket defines the runtime metadata needed to keep query-table column
styling attached to the correct column when the SQL result set changes
slightly.

## Files To Modify

- `src/state/query_result.rs`
- `src/state/query_table_column_matching.rs`
- `src/state/mod.rs` if the new helper must be re-exported
- `src/ui/workspace/page/layout_adapter.rs` if it needs the new helper type

## Exact Changes

- [x] Keep `QueryTableColumnV1` as the persisted per-widget column record.
  Do not move query-table styling into a shared report-level structure.
- [x] Add a runtime helper type or helper function set that can describe one
  current query result column with these fields:
  - `source_id: Option<String>`
  - `name: String`
  - `index: usize`
  - `value_type: ColumnValueTypeV1`
- [x] Add a pure helper that derives a stable runtime column key from the
  current column metadata.
  - Prefer `source_id` when the driver provides it.
  - Fall back to a deterministic name-based key when `source_id` is missing.
  - The helper must not depend on GTK state.
- [x] Add a helper that converts runtime query metadata into the saved
  `QueryTableColumnV1` shape used by the widget editor.
- [ ] Keep the current `source_id`-first matching behavior in
  `match_query_column`.
- [x] Make sure `CurrentQueryColumnV1` can still represent the current
  database output in a form that the query-table reconciliation step can use
  later.
- [x] Do not add any query-table inspector UI in this ticket.
- [x] Do not change preview or PDF pagination in this ticket.

## Tests To Add

In `src/state/query_table_column_matching.rs`, add `#[cfg(test)] mod tests`.

### `derive_query_table_column_key_prefers_source_id_when_available`

- [x] Build a current query column with `source_id = Some("stable-id")`.
- [x] Derive the runtime key.
- [x] Assert the key is based on the source ID, not the display name.

### `derive_query_table_column_key_falls_back_to_name_when_source_id_is_missing`

- [x] Build a current query column with no source ID and the name `amount`.
- [x] Derive the runtime key.
- [x] Assert the derived key is deterministic and name-based.

### `current_query_column_metadata_is_preserved_for_matching`

- [x] Build a current query column with a source ID, name, index, and value
  type.
- [x] Convert it through the new helper path.
- [x] Assert the values survive unchanged.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
