# 16 Text Frame Constructors

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Add `impl TextFrameObjectV1` directly below the `TextFrameObjectV1` struct.
- [x] Add function:
  - signature: `pub(crate) fn literal(value: String) -> Self`
  - behavior: returns `Self { runs: vec![TextRunV1::Literal { value }] }`
- [x] Add function:
  - signature: `pub(crate) fn report_title() -> Self`
  - behavior: returns `Self { runs: vec![TextRunV1::ReportTitle] }`
- [x] Add function:
  - signature: `pub(crate) fn generated_date(format: Option<String>) -> Self`
  - behavior: returns `Self { runs: vec![TextRunV1::GeneratedDate { format }] }`
- [x] Add header comments for all three functions.
- [x] Do not add font or style fields in this task.

## Tests To Add

In `src/state/report_layout.rs` tests, add:

- test name: `text_frame_literal_constructor_creates_one_literal_run`

Assertions:

- [x] `TextFrameObjectV1::literal("Hello".to_string())` has exactly one run.
- [x] The run is `TextRunV1::Literal { value }`.
- [x] `value == "Hello"`.

Add test:

- test name: `text_frame_generated_value_constructors_create_expected_runs`

Assertions:

- [x] `TextFrameObjectV1::report_title()` has one run equal to `TextRunV1::ReportTitle`.
- [x] `TextFrameObjectV1::generated_date(Some("%Y".to_string()))` has one `GeneratedDate` run.
- [x] The generated date run has format `Some("%Y".to_string())`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added constructors for literal, report title, and generated date text frames.
- Added tests for literal and generated-value constructor output.
- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
