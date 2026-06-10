# 18 Query Table Column Source

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find `QueryTableColumnV1`.
- [x] Directly before it, add enum `QueryColumnSourceV1`.
- [x] `QueryColumnSourceV1` derives `Clone, Debug, PartialEq, Serialize, Deserialize`.
- [x] Add serde attributes:
  - `#[serde(tag = "kind", rename_all = "snake_case")]`
- [x] Variants:
  - `Field { source_id: Option<String>, name: String }`
  - `Expression { expression: String }`
- [x] Add a header comment explaining that this describes where a table column value comes from.
- [x] Update `QueryTableColumnV1` fields so it contains:
  - `pub(crate) id: String`
  - `pub(crate) source: QueryColumnSourceV1`
  - `pub(crate) label: String`
  - `#[serde(default = "default_true")] pub(crate) visible: bool`
  - `#[serde(default, skip_serializing_if = "Option::is_none")] pub(crate) original_name: Option<String>`
  - `#[serde(default, skip_serializing_if = "Option::is_none")] pub(crate) last_seen_name: Option<String>`
  - `#[serde(default, skip_serializing_if = "Option::is_none")] pub(crate) expression_signature: Option<String>`
  - `#[serde(default)] pub(crate) last_seen_index: Option<usize>`
- [x] If `QueryTableColumnV1` already has `width`, keep it unchanged.
- [x] If `QueryTableColumnV1` already has formatting fields, keep them unchanged.
- [x] Add `impl QueryTableColumnV1`.
- [x] Add constructor:
  - signature: `pub(crate) fn field(id: String, name: String, label: String) -> Self`
- [x] Constructor values:
  - `source: QueryColumnSourceV1::Field { source_id: None, name: name.clone() }`
  - `label`
  - `visible: true`
  - `original_name: Some(name.clone())`
  - `last_seen_name: Some(name)`
  - `expression_signature: None`
  - `last_seen_index: None`
  - use existing defaults for any kept fields like `width`
- [x] Do not add matching logic in this task.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `query_table_column_source_field_serializes_kind_name_and_source_id`

Test body requirements:

- [x] Create `QueryColumnSourceV1::Field { source_id: Some("db-id".to_string()), name: "amount".to_string() }`.
- [x] Serialize it with `serde_json::to_value`.
- [x] Assert `"kind" == "field"`.
- [x] Assert `"source_id" == "db-id"`.
- [x] Assert `"name" == "amount"`.

Add test:

- test name: `query_table_column_field_constructor_sets_identity_names_and_visible_default`

Assertions:

- [x] Create `QueryTableColumnV1::field("col-1".to_string(), "amount".to_string(), "Amount".to_string())`.
- [x] Assert `id == "col-1"`.
- [x] Assert `label == "Amount"`.
- [x] Assert `visible == true`.
- [x] Assert `original_name == Some("amount".to_string())`.
- [x] Assert `last_seen_name == Some("amount".to_string())`.
- [x] Match `source` as field and assert field name is `"amount"`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `QueryColumnSourceV1`.
- Expanded `QueryTableColumnV1` with source, label, visibility, and matching metadata fields while keeping `width`.
- Added `QueryTableColumnV1::field`.
- Added serialization and constructor tests.
- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
