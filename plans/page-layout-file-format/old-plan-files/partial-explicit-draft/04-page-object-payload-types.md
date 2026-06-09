# 04-page-object-payload-types

Expected result: `cargo build` should pass after this task.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

Add these payload structs after `PageEditorSettingsV1` and before `PageObjectV1`:

- [ ] `ImageFrameObjectV1`
  - fields: `pub(crate) asset_id: String`
- [ ] `QueryRefV1`
  - fields: `pub(crate) query_name: String`
- [ ] `TextFrameObjectV1`
  - fields: `pub(crate) runs: Vec<TextRunV1>`
  - if `TextRunV1` does not exist yet, create a temporary enum with one variant: `Text { value: String }`
- [ ] `LineObjectV1`
  - fields: `pub(crate) start: PointV1`, `pub(crate) end: PointV1`, `pub(crate) stroke: StrokeV1`
- [ ] `StrokeV1`
  - fields: `pub(crate) color: String`, `pub(crate) width: LengthV1`, `pub(crate) dash: StrokeDashV1`, `pub(crate) alpha: u8`
- [ ] `QueryTableFrameObjectV1`
  - fields: `pub(crate) query_ref: QueryRefV1`, `pub(crate) table: QueryTableObjectV1`
- [ ] Derive `Clone, Debug, PartialEq, Serialize, Deserialize` for all payload structs.
- [ ] Do not change `PageObjectV1` in this task.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- `stroke_payload_defaults_can_be_constructed`

Create a `StrokeV1` manually with:

- `color: "#000000"`
- `width: LengthV1::points(1.0)`
- `dash: StrokeDashV1::Solid`
- `alpha: default_alpha()`

Assertions:

- [ ] color is `"#000000"`
- [ ] width value is `1.0`
- [ ] dash is `StrokeDashV1::Solid`
- [ ] alpha is `255`

This test is expected to pass.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

