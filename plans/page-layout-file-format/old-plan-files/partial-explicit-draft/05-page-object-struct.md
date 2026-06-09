# 05-page-object-struct

Expected result: `cargo build` should pass after this task.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [ ] Replace the current placeholder `pub(crate) enum PageObjectV1 { Image(String), Table(String) }`.
- [ ] Add enum `PageObjectKindV1` before `PageObjectV1`.
- [ ] `PageObjectKindV1` must derive `Clone, Debug, PartialEq, Serialize, Deserialize`.
- [ ] Add `#[serde(tag = "kind", rename_all = "snake_case")]` to `PageObjectKindV1`.
- [ ] Add variants:
  - `ImageFrame(ImageFrameObjectV1)`
  - `QueryTable(QueryTableFrameObjectV1)`
  - `TextFrame(TextFrameObjectV1)`
  - `Line(LineObjectV1)`
- [ ] Add struct `PageObjectV1`.
- [ ] `PageObjectV1` must derive `Clone, Debug, PartialEq, Serialize, Deserialize`.
- [ ] Fields:
  - `pub(crate) id: String`
  - `pub(crate) page_id: String`
  - `pub(crate) bounds: RectV1`
  - `#[serde(default)] pub(crate) z_index: i32`
  - `#[serde(default = "default_true")] pub(crate) visible: bool`
  - `#[serde(default)] pub(crate) locked: bool`
  - `pub(crate) kind: PageObjectKindV1`
- [ ] Do not add constructors in this task.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- `page_object_defaults_visible_true_locked_false`

Create a `PageObjectV1` as JSON without `visible` and `locked`, deserialize it, and assert:

- [ ] `object.visible == true`
- [ ] `object.locked == false`
- [ ] `object.z_index == 0`
- [ ] `matches!(object.kind, PageObjectKindV1::TextFrame(_))`

This test is expected to pass.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

