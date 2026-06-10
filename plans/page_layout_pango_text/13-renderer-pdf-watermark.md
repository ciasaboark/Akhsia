# 13 - Renderer PDF Watermark

## Goal
Update the renderer PDF path so watermark text uses the same measured-width placement as the preview renderer while keeping rotation and tiling intact.

## Files to Modify

- Update `src/ui/workspace/page_layout/renderer/pdf.rs`

## Implementation

Change `build_watermark_content(...)` so it:

- measures the watermark text through the shared Pango helper
- uses the measured layout width for repeated tile spacing
- keeps the existing `-45deg` rotation
- keeps the existing repeat placement behavior
- keeps the existing PDF color and underline behavior
- if this ticket switches PDF emission to a Cairo-backed layout path, use the `pangocairo` crate's `create_layout()` / `show_layout()` APIs explicitly; do not use `pango::cairo`

Do not change the preview renderer in this ticket.

## Tests to Add

Add this unit test in `src/ui/workspace/page_layout/renderer/pdf.rs`:

- `build_watermark_content_uses_measured_layout_width_for_tiling`

The test should verify:

- repeated watermark placement uses the measured layout width instead of the raw string length

## Verification

Run:

- `cargo test ui::workspace::page_layout::renderer::pdf -- --nocapture`
- `cargo build`

## Completion Criteria

- Renderer PDF watermark drawing uses the shared Pango helper.
- Rotation and repeat placement still work.
- The PDF watermark test passes.
