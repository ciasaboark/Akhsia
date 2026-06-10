# 06-render-order-helper

Expected result: `cargo build` should pass after this task.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [ ] Add function `pub(crate) fn objects_in_render_order(objects: &[PageObjectV1]) -> Vec<&PageObjectV1>`.
- [ ] Put the function after the `PageObjectV1` struct.
- [ ] Implementation must:
  - create `Vec<(usize, &PageObjectV1)>` from `objects.iter().enumerate()`
  - sort by `object.z_index`
  - use original index as tie-breaker
  - return only object references
- [ ] Do not mutate the input slice or any object.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- `objects_in_render_order_sorts_by_z_index_and_preserves_ties`

Create three objects in saved order:

- `id: "middle"`, `z_index: 20`
- `id: "first-tie"`, `z_index: 10`
- `id: "second-tie"`, `z_index: 10`

Assertions:

- [ ] returned order is `["first-tie", "second-tie", "middle"]`
- [ ] original vector order is still `["middle", "first-tie", "second-tie"]`

This test is expected to pass.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

