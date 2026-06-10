# 01 - Shared Pango Text Layout Helpers

## Goal
Create a shared helper module that all preview and PDF text paths can use to build, measure, and align Pango text layouts.

## Files to Modify

- Add `src/ui/workspace/page_layout/common/text_layout.rs`
- Update `src/ui/workspace/page_layout/common/mod.rs` to export the new module

## Implementation

This ticket is pure helper code only. It must not modify any editor, preview, or PDF drawing function, and it must not call any Cairo or PangoCairo paint API.

Add the following public(crate) items to `src/ui/workspace/page_layout/common/text_layout.rs`:

- `pub(crate) struct PangoTextLayoutSpec<'a>`
  - `pub(crate) text: &'a str`
  - `pub(crate) width_points: f64`
  - `pub(crate) font_family: Option<&'a str>`
  - `pub(crate) font_size_pt: f64`
  - `pub(crate) bold: bool`
  - `pub(crate) italic: bool`
  - `pub(crate) underline: bool`
  - `pub(crate) alignment: TextAlignmentV1`
  - `pub(crate) wrap: bool`
  - `pub(crate) ellipsize: gtk::pango::EllipsizeMode`

- `pub(crate) fn pango_layout_width_units(width_points: f64) -> i32`
  - Convert a point-based width into the integer width expected by `PangoLayout`.
  - Clamp negative widths to zero before converting.

- `pub(crate) fn pango_text_alignment_offset(frame_width_points: f64, text_width_points: f64, alignment: TextAlignmentV1) -> f64`
  - Return the x-offset for left, center, and right alignment.
  - Keep the result non-negative.

- `pub(crate) fn build_pango_text_layout(context: &gtk::pango::Context, spec: &PangoTextLayoutSpec<'_>) -> gtk::pango::Layout`
  - Create a new `PangoLayout`.
  - Set the text.
  - Set the width.
  - Set single-line or wrap mode from the spec.
  - Apply the font family, size, bold, italic, underline, and alignment from the spec.
  - Apply the requested ellipsize mode.
  - Do not draw anything. This helper only returns the configured layout.

Add or update type/function header comments for each new item.

## Tests to Add

Add these focused unit tests in `src/ui/workspace/page_layout/common/text_layout.rs`:

- `pango_layout_width_units_converts_points_to_pango_units`
- `pango_text_alignment_offset_returns_left_center_and_right_offsets`
- `build_pango_text_layout_sets_width_alignment_and_ellipsize`

The tests should verify:

- width conversion is stable and clamps negative widths to zero
- left alignment returns zero offset
- center alignment returns half the remaining width
- right alignment returns the full remaining width
- the built layout uses the requested width and ellipsize mode

## Verification

Run:

- `cargo test ui::workspace::page_layout::common::text_layout -- --nocapture`
- `cargo build`

## Completion Criteria

- The new helper module compiles.
- The new helper tests pass.
- The module is exported from `common/mod.rs`.
