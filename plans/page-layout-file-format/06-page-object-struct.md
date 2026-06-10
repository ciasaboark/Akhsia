# 06 Page Object Struct

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find the current `PageObjectV1` placeholder.
- [x] Replace the placeholder with a struct named `PageObjectV1`.
- [x] `PageObjectV1` must derive `Clone, Debug, PartialEq, Serialize, Deserialize`.
- [x] Fields must be exactly:
  - `pub(crate) id: String`
  - `pub(crate) page_id: String`
  - `pub(crate) bounds: RectV1`
  - `#[serde(default)] pub(crate) z_index: i32`
  - `#[serde(default = "default_true")] pub(crate) visible: bool`
  - `#[serde(default)] pub(crate) locked: bool`
  - `#[serde(flatten)] pub(crate) kind: PageObjectKindV1`
- [x] Add a header comment explaining that this is the shared wrapper around all objects placed on report pages.
- [x] Use the existing helper function `default_true` for the `visible` serde default. Do not add a duplicate helper.
- [x] Add `impl PageObjectV1`.
- [x] Add constructor:
  - signature: `pub(crate) fn new(id: String, page_id: String, bounds: RectV1, kind: PageObjectKindV1) -> Self`
  - returned defaults:
    - `z_index: 0`
    - `visible: true`
    - `locked: false`
- [x] Confirm `PageLayoutV1.objects` is still typed as `Vec<PageObjectV1>` after replacing the placeholder.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `page_object_new_sets_identity_bounds_kind_and_interaction_defaults`

Test body requirements:

- [x] Create bounds with `RectV1::new(LengthV1::points(1.0), LengthV1::points(2.0), LengthV1::points(3.0), LengthV1::points(4.0))`.
- [x] Create kind `PageObjectKindV1::TextFrame(TextFrameObjectV1 { text: "Hello".to_string() })`.
- [x] Create object with ID `"object-1"` and page ID `"page-1"`.
- [x] Assert object ID is `"object-1"`.
- [x] Assert page ID is `"page-1"`.
- [x] Assert bounds width value is `3.0`.
- [x] Assert `z_index == 0`.
- [x] Assert `visible == true`.
- [x] Assert `locked == false`.
- [x] Match the kind and assert text is `"Hello"`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Replaced `PageObjectV1` enum placeholder with struct containing:
  - Identity fields: `id: String`, `page_id: String`
  - Geometry field: `bounds: RectV1`
  - Interaction fields: `z_index: i32`, `visible: bool`, `locked: bool`
  - Kind field: `kind: PageObjectKindV1` (with serde flatten)
- Added `impl PageObjectV1` with `new()` constructor setting defaults
- Added test verifying all fields and defaults
- `cargo build` passed with no errors (29 warnings, but no errors).
- `cargo test` passed (222 tests total, including the new test).

