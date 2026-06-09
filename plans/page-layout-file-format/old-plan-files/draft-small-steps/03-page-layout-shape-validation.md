# 03-page-layout-shape-validation: Validate page layout shape and geometry invariants

Expected result: `cargo build` should pass after this task.

## Goal

Add pure validation for page layout shape and basic geometry. Do not render anything.

## Target Files

- `src/state/report_layout.rs`
- Or a new file: `src/state/report_layout_validation.rs`
- If adding a new file, update `src/state/mod.rs`.

## Steps

- [ ] Add `validate_page_layout(layout: &PageLayoutV1) -> Result<(), Vec<String>>`.
- [ ] Return all validation errors that are easy to collect in one pass.
- [ ] Error if `layout.layout_version != 1`.
- [ ] Error if `layout.page_definitions` is empty.
- [ ] Error if any `PageDefinitionV1.id` is blank.
- [ ] Error if any `PageObjectV1.id` is blank.
- [ ] Error if any object `bounds.width` or `bounds.height` is not greater than zero.
- [ ] Error if any custom paper size width or height is not greater than zero.
- [ ] Do not mutate or auto-fix the layout.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add unit tests for empty page definitions and zero-width object bounds. These tests are expected to pass.

