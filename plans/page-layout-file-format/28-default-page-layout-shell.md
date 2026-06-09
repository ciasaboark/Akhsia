# 28 Default Page Layout Shell

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/mod.rs`
- `src/state/default_page_report.rs`

## Exact Changes

### `src/state/mod.rs`

- [x] Add `pub(crate) mod default_page_report;`.

### `src/state/default_page_report.rs`

- [x] Create this new file.
- [x] Import the needed types from `super::report_layout`.
- [x] Add function:
  - signature: `pub(crate) fn build_default_page_layout_for_query(query_name: String) -> PageLayoutV1`
- [x] Function behavior in this task:
  - Create `let mut layout = PageLayoutV1::default();`.
  - Set `layout.page_setup = PageSetupV1::default_letter_portrait();`.
  - Set `layout.page_definitions` to exactly one item: `PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string())`.
  - Add one query table object to `layout.objects`.
- [x] Query table object details:
  - object ID: `"query-table-1"`
  - page ID: `"page-1"`
  - bounds: x `36pt`, y `96pt`, width `540pt`, height `600pt`
  - kind: `PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 { query_name, table: QueryTableObjectV1::new() })`
  - z index: leave constructor default `0`
  - visible: leave constructor default `true`
  - locked: leave constructor default `false`
- [x] Do not add title, date, or line objects in this task.

## Test To Add

In `src/state/default_page_report.rs`, add `#[cfg(test)] mod tests`.

Add test:

- test name: `build_default_page_layout_for_query_creates_one_letter_page_and_query_table`

Assertions:

- [x] `layout.layout_version == 1`.
- [x] `layout.page_definitions.len() == 1`.
- [x] First page ID is `"page-1"`.
- [x] First page width is `612.0`.
- [x] First page height is `792.0`.
- [x] `layout.objects.len() == 1`.
- [x] First object ID is `"query-table-1"`.
- [x] First object page ID is `"page-1"`.
- [x] First object bounds x is `36.0`.
- [x] First object bounds y is `96.0`.
- [x] Match first object kind as query table and assert query name is the input `"sales"`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
