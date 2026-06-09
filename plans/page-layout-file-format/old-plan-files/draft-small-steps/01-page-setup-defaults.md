# 01-page-setup-defaults: Add default page setup and page definition builders

Expected result: `cargo build` should pass after this task.

## Goal

Add the small constructors needed to create a default blank page report page.

## Target Files

- `src/state/report_layout.rs`

## Steps

- [ ] Inspect the existing `LengthV1`, `InsetsV1`, `PaperSizeV1`, `PageSetupV1`, and `PageDefinitionV1` types.
- [ ] Add `PageSetupV1::default_letter_portrait()` if it does not already exist.
- [ ] The helper must use Letter paper, Portrait orientation, 0.25 inch margins on all sides, and no background color.
- [ ] Add `PageDefinitionV1::new_default(id: String, name: String)` if it does not already exist.
- [ ] The page definition helper should use Letter portrait dimensions in points: width `612.0`, height `792.0`.
- [ ] Do not generate IDs in this task. Accept `id` and `name` as arguments.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add or update unit tests in `src/state/report_layout.rs`. The tests are expected to pass.

