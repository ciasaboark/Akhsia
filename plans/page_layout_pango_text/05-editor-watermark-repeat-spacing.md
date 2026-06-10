# 05 - Editor Watermark Repeat Spacing

## Goal
Update the editor watermark repeat logic so repeated watermark tiles use measured text width instead of raw Cairo text extents.

## Files to Modify

- Update `src/ui/workspace/page_layout/common/watermark.rs`
- Update `src/ui/workspace/page_layout/editor/canvas.rs` only if the draw path needs to pass the measured width into the shared helper

## Implementation

Change the repeated watermark path so:

- the repeat step uses the measured layout width from the Pango helper
- the center row remains unshifted
- rows above the center row still shift left
- rows below the center row still shift right
- the existing `repeat` flag still controls whether the tiled path runs at all

If a shared helper needs a new parameter, prefer a small pure function in `common/watermark.rs` over inlining the math in `canvas.rs`.

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/common/watermark.rs`:

- `watermark_repeat_step_uses_the_measured_text_width`
- `watermark_row_offset_scales_with_font_size`

The tests should verify:

- the repeat step changes when the measured width changes
- the row offset stays zero on the center row
- rows above and below the center row move in opposite directions

## Verification

Run:

- `cargo test ui::workspace::page_layout::common::watermark -- --nocapture`
- `cargo build`

## Completion Criteria

- Repeated watermark tiling uses measured text width.
- The row offset behavior is unchanged except for the new measured spacing.
- The new helper tests pass.
