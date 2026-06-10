# 03 Layout Geometry Primitives

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find the `InsetsV1` struct and its `impl InsetsV1`.
- [x] Directly after `impl InsetsV1`, add a new struct named `PointV1`.
- [x] `PointV1` must derive `Clone, Debug, PartialEq, Serialize, Deserialize`.
- [x] `PointV1` fields:
  - `pub(crate) x: LengthV1`
  - `pub(crate) y: LengthV1`
- [x] Add a header comment explaining that `PointV1` stores a page-space coordinate.
- [x] Directly after `PointV1`, add a new struct named `RectV1`.
- [x] `RectV1` must derive `Clone, Debug, PartialEq, Serialize, Deserialize`.
- [x] `RectV1` fields:
  - `pub(crate) x: LengthV1`
  - `pub(crate) y: LengthV1`
  - `pub(crate) width: LengthV1`
  - `pub(crate) height: LengthV1`
- [x] Add a header comment explaining that `RectV1` stores the position and size of a page object.
- [x] Add `impl RectV1`.
- [x] In that `impl`, add:
  - signature: `pub(crate) fn new(x: LengthV1, y: LengthV1, width: LengthV1, height: LengthV1) -> Self`
  - body must assign all four arguments to the matching fields.
- [x] Do not use raw `f64` fields in `PointV1` or `RectV1`.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `rect_v1_new_preserves_position_and_size`

Test body requirements:

- [x] Create a rect with:
  - `x: LengthV1::points(10.0)`
  - `y: LengthV1::points(20.0)`
  - `width: LengthV1::points(300.0)`
  - `height: LengthV1::points(400.0)`
- [x] Assert each field value is exactly the value passed in.
- [x] Assert each field unit is `LengthUnitV1::Pt`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `PointV1` struct to store page-space coordinates with LengthV1 x and y fields.
- Added `RectV1` struct to store position and size of page objects with LengthV1 fields.
- Added `impl RectV1` with `new()` constructor.
- Added test verifying rect dimensions and units.
- `cargo build` passed with no errors (35 warnings, but no errors).
- `cargo test` passed (218 tests total, including the new test).

