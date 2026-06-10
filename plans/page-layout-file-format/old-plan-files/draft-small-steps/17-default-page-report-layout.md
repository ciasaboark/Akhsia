# 17-default-page-report-layout: Create a default page report layout from the first query

Expected result: `cargo build` should pass after this task.

## Goal

Create a useful default `ReportLayoutV5::Page` for converting a simple table report into a page report.

## Target Files

- New file: `src/state/default_page_report.rs`
- `src/state/mod.rs`
- `src/state/report_layout.rs` only for tiny missing constructors

## Steps

- [ ] Add a pure function that accepts report title, first query name, optional current result column metadata, and an ID factory closure.
- [ ] Return `ReportLayoutV5::Page(PageLayoutV1 { ... })`.
- [ ] Use one page definition.
- [ ] Use Letter paper, Portrait orientation, and 0.25 inch margins.
- [ ] Add two horizontal line objects near the top.
- [ ] Add a date/time text frame aligned right if alignment exists; otherwise just add the text frame.
- [ ] Add a centered title text frame if alignment exists; otherwise just add the text frame.
- [ ] Add a query table object bound to the first query.
- [ ] Create one `QueryTableColumnV1` per provided result column.
- [ ] Use auto column sizing if the model has a sizing field.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add tests that the default layout has exactly one page definition, includes a query table bound to the first query, and uses `layout_version: 1`. These tests are expected to pass.

