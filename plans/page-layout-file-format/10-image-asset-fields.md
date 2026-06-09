# 10 Image Asset Fields

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find `ImageAssetV1`.
- [x] Ensure it derives `Clone, Debug, PartialEq, Serialize, Deserialize`.
- [x] Update fields so the struct contains exactly these fields:
  - `pub(crate) id: String`
  - `pub(crate) data_base64: String`
  - `pub(crate) mime_type: String`
  - `#[serde(skip_serializing_if = "Option::is_none")] pub(crate) original_filename: Option<String>`
- [x] Do not add serde defaults to `id`, `data_base64`, or `mime_type`.
- [x] Add a header comment explaining that image assets are embedded in the report file and referenced by page objects.
- [x] Add `impl ImageAssetV1`.
- [x] Add constructor:
  - signature: `pub(crate) fn new(id: String, mime_type: String, data_base64: String, original_filename: Option<String>) -> Self`
  - returned fields:
    - `id`
    - `data_base64`
    - `mime_type`
    - `original_filename`
- [x] Do not add image file reading in this task.
- [x] Do not add base64 encoding in this task.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `image_asset_new_preserves_id_mime_data_and_original_filename`

Test body requirements:

- [x] Create an asset with:
  - id `"logo"`
  - mime type `"image/png"`
  - data `"abc123"`
  - original filename `Some("logo.png".to_string())`
- [x] Assert each field exactly matches those values.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Updated `ImageAssetV1` struct with four fields: `id`, `data_base64`, `mime_type`, and `original_filename` (optional).
- Added header comment explaining embedded image assets and their use.
- Added `impl ImageAssetV1` with `new()` constructor.
- Added test verifying all field values are preserved.
- `cargo build` passed with no errors (33 warnings, but no errors).
- `cargo test` passed (228 tests total, including the new test).

