# 10 - Renderer Preview Text Frame And Date

## Goal
Update the renderer preview path so text frames and current-date widgets use the same Pango-based layout and clipping behavior as the editor preview.

## Files to Modify

- Update `src/ui/workspace/page_layout/renderer/preview.rs`

## Implementation

Change these functions to use the shared Pango helper path:

- `draw_text_frame(...)`
- `draw_current_date(...)`

The changes should:

- build `PangoLayout` values through `src/ui/workspace/page_layout/common/text_layout.rs`
- clip each widget to its bounds before drawing
- center text vertically using the layout height
- keep the existing color, underline, and alignment behavior
- if this ticket chooses to paint a Pango layout directly, use the `pangocairo` crate's `show_layout()` API on the existing Cairo context; do not use `pango::cairo`

Add a small private helper if needed to avoid repeating the clip/draw/restore sequence. A good helper name would be:

- `fn draw_pango_text_layout(...)`

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/renderer/preview.rs`:

- `preview_text_frame_clips_text_to_widget_bounds`
- `preview_current_date_preserves_alignment_with_clipped_bounds`

The tests should verify:

- long preview text does not spill outside the widget bounds
- alignment still works when the text is wider than the frame
- the renderer preview keeps the same alignment semantics as the editor preview

## Verification

Run:

- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`
- `cargo build`

## Completion Criteria

- Renderer preview text frames and current-date widgets use the shared Pango helper.
- Long text is clipped to the widget bounds.
- The preview tests pass.
