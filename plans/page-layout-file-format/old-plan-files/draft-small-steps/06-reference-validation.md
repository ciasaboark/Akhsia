# 06-reference-validation: Validate image and query references

Expected result: `cargo build` should pass after this task.

## Goal

Add pure validation for references that can become broken: image asset IDs and query table query names.

## Target Files

- `src/state/report_layout.rs`
- Or the validation/helper file created in task 03.
- `src/report_storage.rs` only if the validator needs access to `ReportBodyV5`.

## Steps

- [ ] Add a pure validator such as `validate_report_layout_refs(...) -> Result<(), Vec<String>>`.
- [ ] The validator needs access to a `PageLayoutV1`, `ReportAssetsV1`, and a slice of `ReportQuery`.
- [ ] Error if an `ImageFrame` object references an image asset ID that does not exist.
- [ ] Error if a `QueryTable` object references a query name that does not exist.
- [ ] Error if duplicate image IDs are detectable in the current asset representation.
- [ ] Error if duplicate page object IDs appear within one page definition/page ID.
- [ ] Do not mutate the report.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add unit tests for missing image asset, missing query reference, and duplicate object ID. These tests are expected to pass.

