# 05 Page Object Kind

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find the current `PageObjectV1` placeholder type.
- [x] Directly before `PageObjectV1`, add these structs if they do not already exist.
- [x] Add `ImageFrameObjectV1`:
  - derives: `Clone, Debug, PartialEq, Serialize, Deserialize`
  - field: `pub(crate) asset_id: String`
  - comment: explains this payload points at an image asset by ID.
- [x] Add `TextFrameObjectV1`:
  - derives: `Clone, Debug, PartialEq, Serialize, Deserialize`
  - field: `pub(crate) text: String`
  - comment: explains this is a temporary plain text frame payload until text runs are added.
- [x] Add `LineObjectV1`:
  - derives: `Clone, Debug, PartialEq, Serialize, Deserialize`
  - fields:
    - `pub(crate) start: PointV1`
    - `pub(crate) end: PointV1`
    - `pub(crate) stroke: StrokeV1`
  - comment: explains this stores a line segment inside a page.
- [x] Add `QueryTableFrameObjectV1`:
  - derives: `Clone, Debug, PartialEq, Serialize, Deserialize`
  - fields:
    - `pub(crate) query_name: String`
    - `pub(crate) table: QueryTableObjectV1`
  - comment: explains this binds a rendered table object to a report query name.
- [x] Find `QueryTableObjectV1`.
- [x] Change `QueryTableObjectV1` so it no longer stores a query identifier. The query name now belongs on `QueryTableFrameObjectV1`.
- [x] `QueryTableObjectV1` fields after this task:
  - `pub(crate) columns: Vec<QueryTableColumnV1>`
- [x] Add `impl QueryTableObjectV1`.
- [x] Add constructor:
  - signature: `pub(crate) fn new() -> Self`
  - body: `Self { columns: Vec::new() }`
- [x] Update any existing tests or constructors that still set `query_id`.
- [x] Add enum `PageObjectKindV1`.
- [x] `PageObjectKindV1` derives: `Clone, Debug, PartialEq, Serialize, Deserialize`.
- [x] Add serde attributes to `PageObjectKindV1`:
  - `#[serde(tag = "kind", rename_all = "snake_case")]`
- [x] Enum variants:
  - `ImageFrame(ImageFrameObjectV1)`
  - `TextFrame(TextFrameObjectV1)`
  - `Line(LineObjectV1)`
  - `QueryTable(QueryTableFrameObjectV1)`
- [x] Do not change `PageObjectV1` from enum to struct in this task.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `page_object_kind_serializes_with_snake_case_kind_tag`

Test body requirements:

- [x] Create `PageObjectKindV1::ImageFrame(ImageFrameObjectV1 { asset_id: "logo".to_string() })`.
- [x] Serialize it with `serde_json::to_value`.
- [x] Assert the serialized value has field `"kind"` equal to `"image_frame"`.
- [x] Assert the serialized value has field `"asset_id"` equal to `"logo"`.

Add test:

- test name: `query_table_object_new_starts_with_no_columns`

Assertions:

- [x] Create `let table = QueryTableObjectV1::new();`.
- [x] Assert `table.columns.is_empty()`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `ImageFrameObjectV1`, `TextFrameObjectV1`, `LineObjectV1`, and `QueryTableFrameObjectV1` structs.
- Added `PageObjectKindV1` enum with serde tagging to serialize with "kind" field using snake_case.
- Modified `QueryTableObjectV1` to remove `query_id` field and add `impl QueryTableObjectV1` with `new()` constructor.
- Added tests for page object kind serialization and query table object construction.
- `cargo build` passed with no errors (42 warnings, but no errors).
- `cargo test` passed (221 tests total, including the new tests).

