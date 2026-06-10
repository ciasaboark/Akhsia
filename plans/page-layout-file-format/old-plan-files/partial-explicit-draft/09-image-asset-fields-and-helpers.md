# 09-image-asset-fields-and-helpers

Expected result: `cargo build` should pass after this task.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [ ] Find `ImageAssetV1`.
- [ ] Add fields if missing:
  - `pub(crate) id: String`
  - `#[serde(skip_serializing_if = "Option::is_none")] pub(crate) original_filename: Option<String>`
- [ ] Keep existing fields:
  - `data_base64`
  - `mime_type`
- [ ] Add `impl ImageAssetV1`.
- [ ] Add constructor:
  - `pub(crate) fn new(id: String, mime_type: String, data_base64: String, original_filename: Option<String>) -> Self`
- [ ] Constructor must assign all four fields directly.
- [ ] Add `ReportAssetsV1::find_image(&self, id: &str) -> Option<&ImageAssetV1>`.
- [ ] `find_image` must first look up `self.images.get(id)`.
- [ ] Do not add file path loading or base64 encoding.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- `report_assets_find_image_returns_asset_by_id`

Create an asset with ID `logo`, insert it into `ReportAssetsV1.images`, and assert:

- [ ] `assets.is_empty() == false`
- [ ] `assets.find_image("logo").is_some()`
- [ ] returned asset has `mime_type == "image/png"`
- [ ] `assets.find_image("missing").is_none()`

This test is expected to pass.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

