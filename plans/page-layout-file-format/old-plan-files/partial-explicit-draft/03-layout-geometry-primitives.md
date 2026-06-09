# 03-layout-geometry-primitives

Expected result: `cargo build` should pass after this task.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

Add these types after `InsetsV1` and before `ColumnSizingModeV1`:

- [ ] `PointV1`
  - derive `Clone, Copy, Debug, PartialEq, Serialize, Deserialize`
  - fields:
    - `pub(crate) x: LengthV1`
    - `pub(crate) y: LengthV1`
- [ ] `RectV1`
  - derive `Clone, Copy, Debug, PartialEq, Serialize, Deserialize`
  - fields:
    - `pub(crate) x: LengthV1`
    - `pub(crate) y: LengthV1`
    - `pub(crate) width: LengthV1`
    - `pub(crate) height: LengthV1`
- [ ] Add header comments for both types and fields.
- [ ] Do not derive `Eq` because these structs contain `LengthV1`, which contains `f64`.
- [ ] Add `RectV1::new(x: LengthV1, y: LengthV1, width: LengthV1, height: LengthV1) -> Self`.
- [ ] Add `PointV1::new(x: LengthV1, y: LengthV1) -> Self`.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- `geometry_primitives_store_lengths_without_conversion`

Assertions:

- [ ] `PointV1::new(LengthV1::inches(1.0), LengthV1::points(72.0))` preserves both values and units.
- [ ] `RectV1::new(...)` preserves width value `2.0` inches and height value `144.0` points.

This test is expected to pass.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

