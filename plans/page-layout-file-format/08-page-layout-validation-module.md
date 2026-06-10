# 08 Page Layout Validation Module

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/mod.rs`
- `src/state/report_layout_validation.rs`

## Exact Changes

### `src/state/mod.rs`

- [x] Add `pub(crate) mod report_layout_validation;` next to the other `pub(crate) mod ...` declarations.

### `src/state/report_layout_validation.rs`

- [x] Create this new file.
- [x] At the top, import `super::report_layout::PageLayoutV1`.
- [x] Add public-to-crate struct `PageLayoutValidationError`.
- [x] Derive `Clone, Debug, PartialEq, Eq` for `PageLayoutValidationError`.
- [x] Fields:
  - `pub(crate) field: String`
  - `pub(crate) message: String`
- [x] Add a header comment explaining this is a human-readable validation error for report layout files.
- [x] Add function:
  - signature: `pub(crate) fn validate_page_layout(layout: &PageLayoutV1) -> Vec<PageLayoutValidationError>`
- [x] Function behavior for this task only:
  - if `layout.layout_version != 1`, push error with `field: "layout_version"` and message containing `"must be 1"`
  - if `layout.page_definitions.is_empty()`, push error with `field: "page_definitions"` and message containing `"at least one page"`
  - return the vector
- [x] Do not validate objects, images, or queries in this task.

## Tests To Add

In `src/state/report_layout_validation.rs`, add `#[cfg(test)] mod tests`.

Add test `validate_page_layout_rejects_wrong_layout_version`:

- [x] Create `let mut layout = PageLayoutV1::default();`.
- [x] Set `layout.layout_version = 99`.
- [x] Call `validate_page_layout(&layout)`.
- [x] Assert one error has `field == "layout_version"`.
- [x] Assert that error message contains `"must be 1"`.

Add test `validate_page_layout_rejects_empty_page_definitions`:

- [x] Create `let mut layout = PageLayoutV1::default();`.
- [x] Clear `layout.page_definitions`.
- [x] Call `validate_page_layout(&layout)`.
- [x] Assert one error has `field == "page_definitions"`.
- [x] Assert that error message contains `"at least one page"`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Created `src/state/report_layout_validation.rs` with:
  - `PageLayoutValidationError` struct (field and message)
  - `validate_page_layout()` function that checks layout_version and page_definitions
- Added test module with both required tests
- Both tests pass and verify correct error field and message content
- `cargo build` passed with no errors (32 warnings, but no errors).
- `cargo test` passed (225 tests total, including the new tests).

