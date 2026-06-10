# 30 Save Page Layout Using Default Page Builder

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/report_storage.rs`

## Exact Changes

- [x] Add `use crate::state::default_page_report::build_default_page_layout_for_query;` near the existing `crate::state` imports.
- [x] Add private helper function near `save_report`:
  - signature: `fn saved_layout_for_report(report: &ReportDefinition) -> ReportLayoutV5`
- [x] Helper behavior:
  - if `report.layout == ReportLayout::Table`, return `ReportLayoutV5::Table(TableLayoutV1::default())`.
  - if `report.layout == ReportLayout::Page`, find `report.queries.first().map(|query| query.name.clone())`.
  - if no first query exists, use `ReportDefinition::DEFAULT_QUERY_NAME.to_string()`.
  - return `ReportLayoutV5::Page(build_default_page_layout_for_query(query_name))`.
- [x] Add `TableLayoutV1` to the existing `use crate::state::{ ... }` import list.
- [x] In `save_report`, replace `layout: ReportLayoutV5::from(report.layout),` with `layout: saved_layout_for_report(report),`.
- [x] Add an inline comment in `saved_layout_for_report` explaining that the current in-memory report still stores only the workspace layout choice, so page reports save a deterministic default page layout until the editor stores full page object edits.
- [x] Do not change `import_report_v5` in this task.
- [x] Do not remove the existing `impl From<ReportLayout> for ReportLayoutV5`.

## Tests To Add

In `src/report_storage.rs` tests, add:

- test name: `saved_layout_for_report_keeps_table_reports_as_table_layout`

Test body requirements:

- [x] Create a minimal `ReportDefinition` with `layout: ReportLayout::Table`.
- [x] Call `saved_layout_for_report`.
- [x] Assert returned layout is `ReportLayoutV5::Table`.

Add test:

- test name: `saved_layout_for_report_builds_page_layout_from_first_query_name`

Assertions:

- [x] Create a minimal `ReportDefinition` with `layout: ReportLayout::Page`.
- [x] Add first query named `"sales"`.
- [x] Call `saved_layout_for_report`.
- [x] Match returned layout as `ReportLayoutV5::Page`.
- [x] Assert the page layout has one page definition.
- [x] Assert the page layout contains a query table object.
- [x] Assert that query table object query name is `"sales"`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings after promoting `TableLayoutV1` to a normal `state` re-export.
- `cargo test` passed with warnings after adding a test-only `PageObjectKindV1` re-export.
