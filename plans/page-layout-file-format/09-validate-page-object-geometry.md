# 09 Validate Page Object Geometry

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/report_layout_validation.rs`

## Exact Changes

- [x] In `validate_page_layout`, after the existing layout-version and page-definition checks, add validation for every object in `layout.objects`.
- [x] For each object, if `object.id.trim().is_empty()`, push:
  - `field: "objects.id"`
  - message containing `"object id is required"`
- [x] For each object, if `object.page_id.trim().is_empty()`, push:
  - `field: "objects.page_id"`
  - message containing `"page id is required"`
- [x] For each object, if `object.bounds.width.value <= 0.0`, push:
  - `field: "objects.bounds.width"`
  - message containing `"width must be positive"`
- [x] For each object, if `object.bounds.height.value <= 0.0`, push:
  - `field: "objects.bounds.height"`
  - message containing `"height must be positive"`
- [x] Do not validate whether `page_id` exists yet. That belongs in a later task.
- [x] Do not validate image or query references in this task.

## Tests To Add

In `src/state/report_layout_validation.rs` tests, add:

- test name: `validate_page_layout_rejects_blank_object_identity`

Test body requirements:

- [x] Create `let mut layout = PageLayoutV1::default();`.
- [x] Push `PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string())` into `layout.page_definitions`.
- [x] Add one object with `id: "   "` and `page_id: ""`.
- [x] Use `RectV1::new(LengthV1::points(1.0), LengthV1::points(2.0), LengthV1::points(100.0), LengthV1::points(50.0))` for bounds.
- [x] Use `PageObjectKindV1::TextFrame(TextFrameObjectV1 { text: "Hello".to_string() })` for the object kind.
- [x] Call `validate_page_layout`.
- [x] Assert one error has field `"objects.id"`.
- [x] Assert one error has field `"objects.page_id"`.

Add test:

- test name: `validate_page_layout_rejects_non_positive_object_size`

Test body requirements:

- [x] Create `let mut layout = PageLayoutV1::default();`.
- [x] Push `PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string())` into `layout.page_definitions`.
- [x] Add one object with `id: "object-1"` and `page_id: "page-1"`.
- [x] Use bounds `RectV1::new(LengthV1::points(1.0), LengthV1::points(2.0), LengthV1::points(0.0), LengthV1::points(-1.0))`.
- [x] Use `PageObjectKindV1::TextFrame(TextFrameObjectV1 { text: "Hello".to_string() })` for the object kind.
- [x] Call `validate_page_layout`.
- [x] Assert one error has field `"objects.bounds.width"`.
- [x] Assert one error has field `"objects.bounds.height"`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Extended `validate_page_layout()` to validate geometry for each object:
  - Empty object ID triggers error with field "objects.id"
  - Empty page_id triggers error with field "objects.page_id"
  - Non-positive width triggers error with field "objects.bounds.width"
  - Non-positive height triggers error with field "objects.bounds.height"
- Added two tests: one for blank identity, one for non-positive size
- Both tests pass with correct field paths and error messages
- `cargo build` passed with no errors (32 warnings, but no errors).
- `cargo test` passed (227 tests total, including the new tests).

