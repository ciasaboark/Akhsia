# 29 Default Page Layout Decorations

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/default_page_report.rs`

## Exact Changes

- [x] Update `build_default_page_layout_for_query`.
- [x] Keep the query table object from the previous task unchanged except for setting its z-index to `3`.
- [x] Add a title text frame object before the query table object.
- [x] Title object details:
  - object ID: `"report-title"`
  - page ID: `"page-1"`
  - bounds: x `36pt`, y `24pt`, width `360pt`, height `36pt`
  - kind: `PageObjectKindV1::TextFrame(TextFrameObjectV1::report_title())`
  - z index: `0`
- [x] Add a generated date text frame object.
- [x] Date object details:
  - object ID: `"generated-date"`
  - page ID: `"page-1"`
  - bounds: x `396pt`, y `24pt`, width `180pt`, height `24pt`
  - kind: `PageObjectKindV1::TextFrame(TextFrameObjectV1::generated_date(Some("%Y-%m-%d".to_string())))`
  - z index: `1`
- [x] Add one horizontal divider line object.
- [x] Divider object details:
  - object ID: `"header-divider"`
  - page ID: `"page-1"`
  - bounds: x `36pt`, y `72pt`, width `540pt`, height `1pt`
  - kind: `PageObjectKindV1::Line(LineObjectV1::horizontal(LengthV1::points(72.0), LengthV1::points(36.0), LengthV1::points(576.0), StrokeV1::default()))`
  - z index: `2`
- [x] Set query table object z index to `3`.
- [x] Final object order in `layout.objects` must be title, date, divider, query table.

## Test To Add

In `src/state/default_page_report.rs` tests, add:

- test name: `build_default_page_layout_for_query_adds_header_date_divider_and_table_in_order`

Assertions:

- [x] Object IDs in `layout.objects` are exactly:
  - `"report-title"`
  - `"generated-date"`
  - `"header-divider"`
  - `"query-table-1"`
- [x] Object z indexes are exactly `0`, `1`, `2`, `3`.
- [x] First object kind is text frame with one `TextRunV1::ReportTitle`.
- [x] Second object kind is text frame with one `TextRunV1::GeneratedDate`.
- [x] Third object kind is line.
- [x] Fourth object kind is query table.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
