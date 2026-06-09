# 01 Page Setup Default Letter

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/report_layout.rs`

## Exact Changes

- [x] Find the existing `impl Default for PageSetupV1`.
- [x] Directly below that block, add a new `impl PageSetupV1` block if one does not already exist.
- [x] In that `impl`, add this function:
  - name: `default_letter_portrait`
  - signature: `pub(crate) fn default_letter_portrait() -> Self`
  - return type fields:
    - `paper_size: PaperSizeV1::Letter`
    - `orientation: PageOrientationV1::Portrait`
    - `margins: InsetsV1::all(LengthV1::inches(0.25))`
    - `background_color: None`
- [x] Add a header comment explaining that this helper returns the default page setup used when creating a new page report.
- [x] Do not modify `impl Default for PageSetupV1` in this task.
- [x] Do not modify any storage or import code in this task.

## Test To Add

In the existing `#[cfg(test)] mod tests` in `src/state/report_layout.rs`, add:

- test name: `page_setup_default_letter_portrait_uses_letter_portrait_quarter_inch_margins`

Test body requirements:

- [x] Create `let setup = PageSetupV1::default_letter_portrait();`.
- [x] Assert `setup.paper_size == PaperSizeV1::Letter`.
- [x] Assert `setup.orientation == PageOrientationV1::Portrait`.
- [x] Assert `setup.margins.top.value == 0.25`.
- [x] Assert `setup.margins.right.value == 0.25`.
- [x] Assert `setup.margins.bottom.value == 0.25`.
- [x] Assert `setup.margins.left.value == 0.25`.
- [x] Assert all four margin units are `LengthUnitV1::In`.
- [x] Assert `setup.background_color.is_none()`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- Added `impl PageSetupV1` with `default_letter_portrait()` function that returns a page setup with Letter paper size, Portrait orientation, 0.25 inch margins on all sides, and no background color.
- Added header comment explaining the helper function purpose.
- Added test verifying all field values.
- `cargo build` passed with no errors.
- `cargo test` passed (216 tests).

