# 11 - Renderer Preview Watermark

## Goal
Update the renderer preview path so watermark text uses the same Pango-based measurement and clipping behavior as the editor preview while keeping rotation and tiling intact.

## Files to Modify

- Update `src/ui/workspace/page_layout/renderer/preview.rs`

## Implementation

Change `draw_watermark(...)` so it:

- builds a `PangoLayout` through `src/ui/workspace/page_layout/common/text_layout.rs`
- measures the watermark text once before the rotation
- keeps the existing `-45deg` rotation
- keeps the existing repeating tile placement logic
- clips the rotated draw call to the watermark frame
- if this ticket chooses to paint a Pango layout directly, use the `pangocairo` crate's `show_layout()` API on the existing Cairo context; do not use `pango::cairo`

Do not change the PDF path in this ticket.

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/renderer/preview.rs`:

- `preview_watermark_uses_measured_layout_width_for_tiling`
- `preview_watermark_clips_rotated_text_to_the_frame`

The tests should verify:

- repeated watermark placement uses the measured layout width instead of raw string length
- the watermark draw path still respects rotation and clipping

## Verification

Run:

- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`
- `cargo build`

## Completion Criteria

- Renderer preview watermark drawing uses the shared Pango helper.
- Rotation and tiling still work.
- The preview watermark tests pass.
