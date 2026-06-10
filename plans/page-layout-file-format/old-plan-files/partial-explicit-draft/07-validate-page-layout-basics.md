# 07-validate-page-layout-basics

Expected result: `cargo build` should pass after this task.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [ ] Add function `pub(crate) fn validate_page_layout(layout: &PageLayoutV1) -> Result<(), Vec<String>>`.
- [ ] Put it near `objects_in_render_order`.
- [ ] Collect all errors into `Vec<String>`.
- [ ] If `layout.layout_version != 1`, push error containing text `layout_version must be 1`.
- [ ] If `layout.page_definitions.is_empty()`, push error containing text `at least one page definition`.
- [ ] For each page definition with blank trimmed ID, push error containing text `page definition id must not be blank`.
- [ ] Return `Ok(())` if the error vector is empty.
- [ ] Return `Err(errors)` otherwise.
- [ ] Do not validate objects in this task.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- `validate_page_layout_reports_version_and_missing_pages`

Create a `PageLayoutV1` with `layout_version: 2` and empty `page_definitions`.

Assertions:

- [ ] result is `Err`
- [ ] errors include a string containing `layout_version must be 1`
- [ ] errors include a string containing `at least one page definition`

This test is expected to pass.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

