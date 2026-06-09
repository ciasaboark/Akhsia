# 09-line-object-constructor: Add horizontal line object constructor

Expected result: `cargo build` should pass after this task.

## Goal

Add a tiny constructor for horizontal line objects used by default page reports.

## Target Files

- `src/state/report_layout.rs`

## Steps

- [ ] Add a `LineObjectV1` payload type if one does not already exist.
- [ ] Ensure `PageObjectKindV1::Line` can store start, end, and stroke.
- [ ] Add `PageObjectV1::horizontal_line(id: String, page_id: String, start: PointV1, end: PointV1, stroke: StrokeV1) -> Self`.
- [ ] Set `z_index: 10`, `visible: true`, and `locked: false`.
- [ ] Compute `bounds` from min/max start/end coordinates. If unit conversion is not available, assume both points use matching units and preserve that unit.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add a unit test that creates a line and verifies start/end values and kind. The test is expected to pass.

