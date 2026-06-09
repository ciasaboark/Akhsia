# 17 Line Object Constructor

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find `LineObjectV1`.
- [x] Add `impl LineObjectV1`.
- [x] Add function:
  - signature: `pub(crate) fn horizontal(y: LengthV1, x1: LengthV1, x2: LengthV1, stroke: StrokeV1) -> Self`
- [x] Return value:
  - `start: PointV1 { x: x1, y: y.clone() }`
  - `end: PointV1 { x: x2, y }`
  - `stroke`
- [x] Add a header comment explaining this is a convenience constructor for horizontal divider lines.
- [x] Do not add vertical or diagonal constructors in this task.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `line_object_horizontal_uses_same_y_and_expected_x_values`

Test body requirements:

- [x] Create line with `y = 10pt`, `x1 = 20pt`, `x2 = 200pt`, and `StrokeV1::default()`.
- [x] Assert start x value is `20.0`.
- [x] Assert end x value is `200.0`.
- [x] Assert start y value is `10.0`.
- [x] Assert end y value is `10.0`.
- [x] Assert line stroke equals `StrokeV1::default()`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `LineObjectV1::horizontal`.
- Added the required endpoint/stroke test.
- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
