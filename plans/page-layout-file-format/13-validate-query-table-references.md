# 13 Validate Query Table References

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/report_layout_validation.rs`

## Exact Changes

- [x] Extend `validate_page_layout_with_references` from the previous task.
- [x] Do not add query reference checks to `validate_page_layout`; that function does not receive report query names.
- [x] In `validate_page_layout_with_references`, add validation for `PageObjectKindV1::QueryTable`.
- [x] For each query table object, if `query_name.trim().is_empty()`, push:
  - `field: "objects.query_table.query_name"`
  - message containing `"query name is required"`
- [x] For each query table object, if `query_name` is not blank and `query_names` does not contain an equal string, push:
  - `field: "objects.query_table.query_name"`
  - message containing `"missing query"`
- [x] Add duplicate object ID validation to `validate_page_layout`, not only to `validate_page_layout_with_references`:
  - Keep a `HashSet<&str>` of nonblank object IDs seen.
  - If a nonblank ID is already in the set, push field `"objects.id"` with message containing `"duplicate object id"`.
- [x] Do not validate query columns in this task.

## Tests To Add

In `src/state/report_layout_validation.rs` tests, add:

- test name: `validate_page_layout_rejects_missing_query_table_reference`

Test body requirements:

- [x] Create `let mut layout = PageLayoutV1::default();`.
- [x] Push `PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string())` into `layout.page_definitions`.
- [x] Add one object with `PageObjectV1::new`.
- [x] Object ID must be `"query-table-1"`.
- [x] Object page ID must be `"page-1"`.
- [x] Object bounds must be `RectV1::new(LengthV1::points(1.0), LengthV1::points(2.0), LengthV1::points(100.0), LengthV1::points(50.0))`.
- [x] Object kind must be `PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 { query_name: "sales".to_string(), table: QueryTableObjectV1::new() })`.
- [x] Create `let assets = ReportAssetsV1::default();`.
- [x] Create `let query_names: Vec<String> = Vec::new();`.
- [x] Call `validate_page_layout_with_references(&layout, &assets, &query_names)`.
- [x] Assert one error has field `"objects.query_table.query_name"`.
- [x] Assert that error message contains `"missing query"`.

Add test:

- test name: `validate_page_layout_rejects_duplicate_object_ids`

Test body requirements:

- [x] Create `let mut layout = PageLayoutV1::default();`.
- [x] Push `PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string())` into `layout.page_definitions`.
- [x] Add two objects with `PageObjectV1::new`.
- [x] Give both objects `id == "duplicate"`.
- [x] Give both objects `page_id == "page-1"`.
- [x] Give both objects positive bounds using width `100pt` and height `50pt`.
- [x] Give both objects kind `PageObjectKindV1::TextFrame(TextFrameObjectV1 { text: "Hello".to_string() })`.
- [x] Call `validate_page_layout`.
- [x] Assert one error has field `"objects.id"`.
- [x] Assert that error message contains `"duplicate object id"`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added duplicate object ID validation to the shape-only validator.
- Added query table reference validation to the reference-aware validator.
- Added tests for missing query references and duplicate object IDs.
- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
