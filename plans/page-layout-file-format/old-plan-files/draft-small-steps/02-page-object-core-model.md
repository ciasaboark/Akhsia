# 02-page-object-core-model: Add page object bounds, z-index, and kind model

Expected result: `cargo build` should pass after this task.

## Goal

Replace the temporary `PageObjectV1` placeholder enum with a structured page object model that later tasks can build on.

## Target Files

- `src/state/report_layout.rs`

## Required Shape

Add small model types if they do not already exist:

- `PointV1 { x: LengthV1, y: LengthV1 }`
- `RectV1 { x: LengthV1, y: LengthV1, width: LengthV1, height: LengthV1 }`
- `StrokeV1 { color: String, width: LengthV1, dash: StrokeDashV1, alpha: u8 }`
- `PageObjectKindV1`
- `PageObjectV1 { id, page_id, bounds, z_index, visible, locked, kind }`

Suggested page object defaults:

- `z_index: 0`
- `visible: true`
- `locked: false`

## Steps

- [ ] Add the geometry structs with header comments.
- [ ] Add `PageObjectKindV1` variants needed soon: `ImageFrame`, `QueryTable`, `TextFrame`, and `Line`.
- [ ] Keep each variant small. It is acceptable for variant payloads to point to existing placeholder types for now.
- [ ] Change `PageLayoutV1.objects` to `Vec<PageObjectV1>` if needed.
- [ ] Update existing tests and constructors that used the old placeholder enum.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add a focused unit test that serializes a simple `PageObjectV1` with default `visible` and `locked` values. The test is expected to pass.

