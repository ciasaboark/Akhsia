# 08-default-text-frame-constructors: Add default title and run-date text frame constructors

Expected result: `cargo build` should pass after this task.

## Goal

Add small constructors for default report title and run-date text frame objects.

## Target Files

- `src/state/report_layout.rs`

## Steps

- [ ] Add a `TextFrameObjectV1` payload type if one does not already exist.
- [ ] Ensure `PageObjectKindV1::TextFrame` can store text runs.
- [ ] Add `PageObjectV1::report_title_text_frame(id: String, page_id: String, bounds: RectV1) -> Self`.
- [ ] The title constructor should use `TextRunV1::ReportTitle`.
- [ ] Add `PageObjectV1::run_date_text_frame(id: String, page_id: String, bounds: RectV1) -> Self`.
- [ ] The run-date constructor should contain static text `"Date "` plus `TextRunV1::CurrentDateTime { format: Some("M/D/YYYY".to_string()) }`.
- [ ] Both constructors should set `z_index: 30`, `visible: true`, and `locked: false`.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add tests that each constructor returns a `PageObjectKindV1::TextFrame`. These tests are expected to pass.

