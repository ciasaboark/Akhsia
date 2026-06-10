# 02 Page Definition Default Builder

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find the `PageDefinitionV1` struct.
- [x] Directly below the struct, add `impl PageDefinitionV1`.
- [x] In that `impl`, add this function:
  - name: `new_default`
  - signature: `pub(crate) fn new_default(id: String, name: String) -> Self`
  - returned fields:
    - `id`
    - `name`
    - `width: 612.0`
    - `height: 792.0`
- [x] Add a header comment explaining that `612.0 x 792.0` is US Letter size in PDF points.
- [x] Do not add margins, orientation, or paper size to `PageDefinitionV1`.
- [x] Do not modify `PageSetupV1` in this task.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `page_definition_new_default_preserves_identity_and_uses_letter_points`

Test body requirements:

- [x] Create `let page = PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string());`.
- [x] Assert `page.id == "page-1"`.
- [x] Assert `page.name == "Page 1"`.
- [x] Assert `page.width == 612.0`.
- [x] Assert `page.height == 792.0`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `impl PageDefinitionV1` with `new_default()` function that creates a page definition with the given ID/name and US Letter size in PDF points (612.0 x 792.0).
- Added header comment explaining the page dimensions.
- Added test verifying all field values.
- `cargo build` passed with no errors.
- `cargo test` passed (217 tests total, including the new test).

