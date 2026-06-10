# 01-page-setup-default-letter

Expected result: `cargo build` should pass after this task.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [ ] Find `impl Default for PageSetupV1`.
- [ ] Directly below that `impl`, add:
  - `impl PageSetupV1`
  - method `pub(crate) fn default_letter_portrait() -> Self`
- [ ] The method body must return:
  - `paper_size: PaperSizeV1::Letter`
  - `orientation: PageOrientationV1::Portrait`
  - `margins: InsetsV1::all(LengthV1::inches(0.25))`
  - `background_color: None`
- [ ] Do not modify any other model types in this task.

## Test To Add

In the existing `#[cfg(test)] mod tests` in `src/state/report_layout.rs`, add test:

- `page_setup_default_letter_portrait_uses_expected_values`

Assertions:

- [ ] `setup.paper_size == PaperSizeV1::Letter`
- [ ] `setup.orientation == PageOrientationV1::Portrait`
- [ ] all four margins have `value == 0.25`
- [ ] all four margins have `unit == LengthUnitV1::In`
- [ ] `setup.background_color.is_none()`

This test is expected to pass.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

