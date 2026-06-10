# 31 Page Report Fixture

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `tests/fixtures/report_file_v5_page_layout.akh`
- `src/report_storage.rs`

## Exact Changes

### `tests/fixtures/report_file_v5_page_layout.akh`

- [x] Create this new JSON fixture file.
- [x] Use the same top-level v5 report file shape as the existing v5 table layout fixture.
- [x] The fixture must contain:
  - one query named `"sales"`
  - `"layout"` object with `"kind": "page"`
  - page layout with `layout_version: 1`
  - one page definition with ID `"page-1"`
  - one query table object referencing query name `"sales"`
  - one title text frame object using `ReportTitle`
  - one generated date text frame object
  - one line object
- [x] Use stable IDs matching the default layout builder where possible.

### `src/report_storage.rs`

- [x] Add a test that reads this fixture with `fs::read_to_string`.
- [x] Deserialize the JSON directly as `AkhFileV5` with `serde_json::from_str`.
- [x] Do not use `import_report` for this test because `import_report` returns `ReportDefinition`, which currently stores only the workspace layout choice and not the full saved `ReportLayoutV5` object graph.
- [x] Do not create a new parser just for this fixture.

## Test To Add

In `src/report_storage.rs` tests, add:

- test name: `loads_v5_page_layout_fixture_with_page_objects`

Assertions:

- [x] Deserialized fixture has `report.layout` kind `ReportLayoutV5::Page`.
- [x] Page layout has `layout_version == 1`.
- [x] Page layout has one page definition.
- [x] Page layout has exactly four objects.
- [x] At least one object is a query table referencing `"sales"`.
- [x] At least one object is a text frame containing `TextRunV1::ReportTitle`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
