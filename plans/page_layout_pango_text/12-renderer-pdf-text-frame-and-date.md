# 12 - Renderer PDF Text Frame And Date

## Goal
Update the renderer PDF path so text frames and current-date widgets use the same measured-width, clipping, and alignment behavior as the preview renderer.

## Files to Modify

- Update `src/ui/workspace/page_layout/renderer/pdf.rs`

## Implementation

Change these functions to use the shared Pango helper path:

- `build_text_frame_content(...)`
- `build_current_date_content(...)`

The changes should:

- measure text through the shared Pango helper instead of using only raw PDF string width
- emit a clipping rectangle around the widget bounds before text drawing
- keep the existing PDF color, underline, and alignment behavior
- keep the same width-constrained layout semantics as the preview renderer
- if this ticket switches PDF emission to a Cairo-backed layout path, use the `pangocairo` crate's `create_layout()` / `show_layout()` APIs explicitly; do not use `pango::cairo`

If helpful, add a small private helper for repeated PDF text emission, such as:

- `fn emit_pdf_pango_text(...)`

The helper should stay in `renderer/pdf.rs` and should not introduce any new dependency.

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/renderer/pdf.rs`:

- `build_text_frame_content_clips_long_text_in_pdf_output`
- `build_current_date_content_preserves_alignment_when_text_is_long`

The tests should verify:

- the emitted PDF content stream includes a clip around the widget bounds
- long text keeps the same left/center/right placement logic

## Verification

Run:

- `cargo test ui::workspace::page_layout::renderer::pdf -- --nocapture`
- `cargo build`

## Completion Criteria

- Renderer PDF text frames and current-date widgets use the shared Pango helper.
- Long text is clipped to the widget bounds.
- The PDF renderer tests pass.
