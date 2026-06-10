# 16 - Text Layout Vertical Centering

## Goal
Restore vertical centering for Pango text layout drawing so text frames and current-date widgets sit in the middle of their clipped bounds instead of anchoring to the top edge.

## Files to Modify

- Update `src/ui/workspace/page_layout/common/text_layout.rs`
- Update `src/ui/workspace/page_layout/editor/canvas.rs`
- Update `src/ui/workspace/page_layout/renderer/preview.rs`
- Update `src/ui/workspace/page_layout/renderer/pdf.rs`

## Implementation

Add or extend a shared helper in the Pango text layout layer so callers can position a layout vertically inside a frame using the layout height.

Apply that shared vertical positioning to:

- editor text-frame drawing
- editor current-date drawing
- renderer preview text-frame drawing
- renderer preview current-date drawing
- renderer PDF text-frame drawing
- renderer PDF current-date drawing

The updated draw paths should:

- keep the existing clipping behavior
- keep the existing alignment behavior
- keep underline drawing inside the clipped bounds
- continue using `pangocairo::show_layout()` when a Cairo-backed draw call is needed

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/common/text_layout.rs`:

- `pango_text_vertical_offset_centers_layout_within_taller_frame`
- `pango_text_vertical_offset_clamps_when_text_is_taller_than_the_frame`

The tests should verify:

- the helper centers text vertically when there is spare room
- the helper clamps to zero when the layout is taller than the frame

## Verification

Run:

- `cargo test ui::workspace::page_layout::common::text_layout -- --nocapture`
- `cargo test ui::workspace::page_layout::editor::canvas -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::pdf -- --nocapture`
- `cargo build`

## Completion Criteria

- Pango text draws vertically centered in all preview and PDF text paths.
- Clipping and alignment behavior stay unchanged.
- The focused text-layout tests pass.
