# 04 - Editor Watermark Preview Measurement

## Goal
Update the editor watermark preview path so the non-tiled watermark text uses a shared Pango layout for measurement, alignment, and clipping.

## Files to Modify

- Update `src/ui/workspace/page_layout/editor/canvas.rs`

## Implementation

Change `draw_watermark(...)` so the single-watermark draw path:

- builds a `PangoLayout` through `src/ui/workspace/page_layout/common/text_layout.rs`
- uses the frame width as the layout width
- clips the draw call to the watermark frame before rendering any text
- keeps the existing `-45deg` rotation
- keeps the existing font family, font size, bold, italic, underline, and alignment settings
- if this ticket chooses to paint a Pango layout directly, use the `pangocairo` crate's `show_layout()` API on the existing Cairo context; do not use `pango::cairo`

Add one private helper to `canvas.rs`:

- `fn watermark_layout_spec(rect: &RectV1, watermark: &WatermarkObjectV1) -> PangoTextLayoutSpec<'_>`

That helper should:

- use the resolved watermark text
- set `width_points` from the frame width
- set `wrap` to `false`
- set `ellipsize` to `gtk::pango::EllipsizeMode::End`
- preserve the watermark repeat flag in the returned state so the draw path can still branch later

Do not change the repeat-spacing math in this ticket. This ticket only updates the preview draw path for the single watermark text placement and clipping behavior.

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/editor/canvas.rs`:

- `watermark_layout_spec_uses_the_saved_font_size`
- `watermark_layout_spec_preserves_alignment_and_style_flags`

The tests should verify:

- the helper preserves the selected font size
- the helper preserves the stored text alignment
- the helper preserves the bold, italic, and underline flags

## Verification

Run:

- `cargo test ui::workspace::page_layout::editor::canvas -- --nocapture`
- `cargo build`

## Completion Criteria

- The editor watermark preview uses Pango layout for the non-tiled draw path.
- Long watermark text is clipped to the frame bounds.
- The new helper tests pass.
