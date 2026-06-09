# 07 Render Order Helper

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Add a new `impl PageLayoutV1` block directly below the existing `impl Default for PageLayoutV1` block.
- [x] Add function:
  - signature: `pub(crate) fn objects_in_render_order(&self, page_id: &str) -> Vec<&PageObjectV1>`
- [x] Function behavior:
  - collect only objects where `object.page_id == page_id`
  - exclude objects where `object.visible == false`
  - sort by `z_index` ascending
  - if two objects have the same `z_index`, sort by `id` ascending to make order deterministic
  - return references to the original objects, not clones
- [x] Add an inline comment before the sort explaining that ID is a deterministic tie-breaker for stable rendering and tests.
- [x] Do not mutate `self.objects`.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `objects_in_render_order_filters_page_visibility_and_sorts_by_z_index_then_id`

Test body requirements:

- [x] Create a `PageLayoutV1::default()`.
- [x] Push four objects:
  - object ID `"b"`, page `"page-1"`, `z_index = 2`, visible true
  - object ID `"a"`, page `"page-1"`, `z_index = 2`, visible true
  - object ID `"front"`, page `"page-1"`, `z_index = 5`, visible false
  - object ID `"other-page"`, page `"page-2"`, `z_index = 0`, visible true
- [x] Use simple text-frame objects for all four.
- [x] Call `objects_in_render_order("page-1")`.
- [x] Assert returned IDs are exactly `["a", "b"]`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `impl PageLayoutV1` with `objects_in_render_order()` function.
- Function filters objects by page_id and visible status, then sorts by z_index (ascending) and id (ascending for deterministic tie-breaking).
- Function returns references to original objects (no cloning).
- Added inline comment explaining ID as deterministic tie-breaker.
- Added test with four objects (two visible on page-1, one invisible on page-1, one on page-2).
- Test correctly filters to return only visible objects from specified page, sorted by z_index then id.
- `cargo build` passed with no errors (30 warnings, but no errors).
- `cargo test` passed (223 tests total, including the new test).

