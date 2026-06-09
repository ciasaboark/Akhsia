# 05-image-asset-helpers: Add embedded image asset helpers

Expected result: `cargo build` should pass after this task.

## Goal

Make embedded image assets easy to create and look up. Do not add file loading.

## Target Files

- `src/state/report_layout.rs`

## Steps

- [ ] Expand `ImageAssetV1` so it stores `id`, `mime_type`, `data_base64`, and `original_filename`.
- [ ] Add `ImageAssetV1::new(id: String, mime_type: String, data_base64: String, original_filename: Option<String>) -> Self`.
- [ ] Keep `ReportAssetsV1::is_empty()`.
- [ ] Add `ReportAssetsV1::find_image(&self, id: &str) -> Option<&ImageAssetV1>`.
- [ ] Keep `ReportAssetsV1.images` as the persisted image collection. If it is a map, the key is the asset ID.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add tests for `ReportAssetsV1::default().is_empty()` and `find_image`. These tests are expected to pass.

