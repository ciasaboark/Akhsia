# 12 Validate Image References

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/report_layout_validation.rs`

## Exact Changes

- [x] Keep `validate_page_layout(layout: &PageLayoutV1)` as the shape-only validation entry point from earlier tasks.
- [x] Import `PageObjectKindV1` and `ReportAssetsV1` from `super::report_layout`.
- [x] Add a new validation entry point:
  - signature: `pub(crate) fn validate_page_layout_with_references(layout: &PageLayoutV1, assets: &ReportAssetsV1, query_names: &[String]) -> Vec<PageLayoutValidationError>`
- [x] This new function must start with `let mut errors = validate_page_layout(layout);`.
- [x] In this task, do not use `query_names`; leave it named `_query_names` if Rust requires that.
- [x] In `validate_page_layout_with_references`, add validation for `PageObjectKindV1::ImageFrame`.
- [x] For each image frame object, if `asset_id.trim().is_empty()`, push:
  - `field: "objects.image_frame.asset_id"`
  - message containing `"image asset id is required"`
- [x] For each image frame object, if `asset_id` is not blank and `assets.find_image(&asset_id).is_none()`, push:
  - `field: "objects.image_frame.asset_id"`
  - message containing `"missing image asset"`
- [x] Do not validate mime type in this task.
- [x] Return `errors` from `validate_page_layout_with_references`.

## Tests To Add

In `src/state/report_layout_validation.rs` tests, add:

- test name: `validate_page_layout_rejects_blank_image_asset_id`

Test body requirements:

- [x] Create `let mut layout = PageLayoutV1::default();`.
- [x] Push `PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string())` into `layout.page_definitions`.
- [x] Add one object with `PageObjectV1::new`.
- [x] Object ID must be `"image-1"`.
- [x] Object page ID must be `"page-1"`.
- [x] Object bounds must be `RectV1::new(LengthV1::points(1.0), LengthV1::points(2.0), LengthV1::points(100.0), LengthV1::points(50.0))`.
- [x] Object kind must be `PageObjectKindV1::ImageFrame(ImageFrameObjectV1 { asset_id: " ".to_string() })`.
- [x] Call `validate_page_layout_with_references(&layout, &ReportAssetsV1::default(), &[])`.
- [x] Assert one error has field `"objects.image_frame.asset_id"`.
- [x] Assert that error message contains `"image asset id is required"`.

Add test:

- test name: `validate_page_layout_rejects_missing_image_asset_reference`

Test body requirements:

- [x] Create `let mut layout = PageLayoutV1::default();`.
- [x] Push `PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string())` into `layout.page_definitions`.
- [x] Add one image frame object exactly as in the previous test, except use `asset_id: "logo".to_string()`.
- [x] Create `let assets = ReportAssetsV1::default();`.
- [x] Call `validate_page_layout_with_references(&layout, &assets, &[])`.
- [x] Assert one error has field `"objects.image_frame.asset_id"`.
- [x] Assert that error message contains `"missing image asset"`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `validate_page_layout_with_references` for report-level image asset validation.
- Added tests for blank image asset IDs and missing image asset references.
- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
