# 04-render-order-helper: Add z-index render ordering helper

Expected result: `cargo build` should pass after this task.

## Goal

Provide a helper that returns page objects in render order without mutating saved order.

## Target Files

- `src/state/report_layout.rs`
- Or the validation/helper file created in task 03.

## Steps

- [ ] Add `objects_in_render_order(objects: &[PageObjectV1]) -> Vec<&PageObjectV1>`.
- [ ] Sort lower `z_index` before higher `z_index`.
- [ ] Preserve original slice order when two objects have the same `z_index`.
- [ ] Do not reorder the source `Vec`.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add a unit test with equal z-index values and assert the original vector order is unchanged. The test is expected to pass.

