# 33 Final Persistence Rule Tests

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/report_storage.rs`

## Exact Changes

- [x] Add tests only. Do not change production code unless a test exposes a real mismatch with the implemented plan.
- [x] Use existing report save/load helpers from `src/report_storage.rs`.
- [x] Do not use string-only assertions when a structured assertion can be made on loaded data.

## Tests To Add

Add test:

- test name: `saving_page_workspace_report_writes_default_page_layout`

Test body requirements:

- [x] Create a `ReportDefinition` with `layout: ReportLayout::Page`.
- [x] Add one query named `"sales"`.
- [x] Save the report using `save_report`.
- [x] Read the saved file back as text.
- [x] Deserialize the saved JSON directly as `AkhFileV5`.
- [x] Assert saved layout is `ReportLayoutV5::Page`.
- [x] Assert saved page layout has one page definition.
- [x] Assert saved page layout object IDs include `"report-title"`, `"generated-date"`, `"header-divider"`, and `"query-table-1"`.
- [x] Assert the saved query table object still references `"sales"`.
- [x] Do not assert image assets here. The current `ReportDefinition` model does not yet store editable page image assets.

Add test:

- test name: `loading_legacy_v5_table_layout_still_returns_table_layout`

Test body requirements:

- [x] Use the existing v5 table-layout fixture or create a minimal temporary v5 JSON with `"layout": "table"` if that fixture does not exist.
- [x] Deserialize it directly as `AkhFileV5`.
- [x] Assert deserialized layout is `ReportLayoutV5::Table`.
- [x] Assert the table layout has `layout_version == 1`.
- [x] This test protects backward compatibility for existing v5 table-layout drafts.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with existing warnings.
- `cargo test` passed with existing warnings.
