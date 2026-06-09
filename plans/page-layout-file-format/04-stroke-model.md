# 04 Stroke Model

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find `StrokeDashV1`.
- [x] Directly after `StrokeDashV1`, add a new struct named `StrokeV1`.
- [x] `StrokeV1` must derive `Clone, Debug, PartialEq, Serialize, Deserialize`.
- [x] `StrokeV1` fields:
  - `pub(crate) color: String`
  - `pub(crate) width: LengthV1`
  - `pub(crate) dash: StrokeDashV1`
  - `#[serde(default = "default_alpha")] pub(crate) alpha: u8`
- [x] Add a header comment explaining that this describes the visible stroke for line-like page objects.
- [x] Add `impl Default for StrokeV1`.
- [x] The default must return:
  - `color: "#000000".to_string()`
  - `width: LengthV1::points(1.0)`
  - `dash: StrokeDashV1::Solid`
  - `alpha: default_alpha()`
- [x] Do not create line objects in this task.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `stroke_v1_default_is_black_one_point_solid_opaque`

Test body requirements:

- [x] Create `let stroke = StrokeV1::default();`.
- [x] Assert `stroke.color == "#000000"`.
- [x] Assert `stroke.width.value == 1.0`.
- [x] Assert `stroke.width.unit == LengthUnitV1::Pt`.
- [x] Assert `stroke.dash == StrokeDashV1::Solid`.
- [x] Assert `stroke.alpha == 255`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `StrokeV1` struct to describe visible stroke for line-like page objects with color, width, dash pattern, and alpha.
- Added `impl Default for StrokeV1` with default black color, 1.0 point width, solid dash, and full alpha (255).
- Added test verifying all default field values.
- `cargo build` passed with no errors (36 warnings, but no errors).
- `cargo test` passed (219 tests total, including the new test).

