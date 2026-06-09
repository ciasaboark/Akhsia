# 14 Text Run Model

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find `TextFrameObjectV1`.
- [x] Directly before `TextFrameObjectV1`, add enum `TextRunV1`.
- [x] `TextRunV1` must derive `Clone, Debug, PartialEq, Serialize, Deserialize`.
- [x] Add serde attribute:
  - `#[serde(tag = "kind", rename_all = "snake_case")]`
- [x] Add variants:
  - `Literal { value: String }`
  - `ReportTitle`
  - `GeneratedDate { format: Option<String> }`
  - `PageNumber`
- [x] Add a header comment explaining that text runs allow generated values inside text frames.
- [x] Change `TextFrameObjectV1` field from `text: String` to `runs: Vec<TextRunV1>`.
- [x] Update any tests from earlier plan files that construct `TextFrameObjectV1` so they use `runs: vec![TextRunV1::Literal { value: "...".to_string() }]`.

## Test To Add

In `src/state/report_layout.rs` tests, add:

- test name: `text_run_serializes_generated_date_with_kind_tag`

Test body requirements:

- [x] Create `TextRunV1::GeneratedDate { format: Some("%Y-%m-%d".to_string()) }`.
- [x] Serialize it with `serde_json::to_value`.
- [x] Assert field `"kind"` is `"generated_date"`.
- [x] Assert field `"format"` is `"%Y-%m-%d"`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `TextRunV1` with literal and generated-value variants.
- Replaced the temporary text frame string with ordered text runs.
- Updated earlier text-frame tests to construct literal runs.
- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
