# 11 Image Asset Lookup

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find `ReportAssetsV1`.
- [x] Use the existing `impl ReportAssetsV1` block.
- [x] Add method:
  - signature: `pub(crate) fn find_image(&self, id: &str) -> Option<&ImageAssetV1>`
- [x] Method body must return `self.images.get(id)`.
- [x] Do not scan values by `ImageAssetV1.id` in this task.
- [x] Do not mutate `self.images`.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `report_assets_find_image_returns_hash_map_entry_by_id`

Test body requirements:

- [x] Create `let mut assets = ReportAssetsV1::default();`.
- [x] Insert an `ImageAssetV1::new(...)` into `assets.images` with map key `"logo"`.
- [x] Assert `assets.is_empty() == false`.
- [x] Assert `assets.find_image("logo").is_some()`.
- [x] Assert returned asset `id == "logo"`.
- [x] Assert returned asset `mime_type == "image/png"`.
- [x] Assert `assets.find_image("missing").is_none()`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `ReportAssetsV1::find_image` as a direct map lookup by asset ID.
- Added the required lookup test.
- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
