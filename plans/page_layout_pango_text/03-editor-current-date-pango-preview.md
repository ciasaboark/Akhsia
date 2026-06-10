# 03 - Editor Current Date Pango Preview

## Goal
Update the editor preview drawing path for current-date widgets so long date strings are clipped by the widget bounds and alignment continues to work when the rendered text is wider than the frame.

## Files to Modify

- Update `src/ui/workspace/page_layout/editor/canvas.rs`

## Implementation

Change `draw_current_date(...)` to:

- build a `PangoLayout` using the shared helper from `src/ui/workspace/page_layout/common/text_layout.rs`
- set the layout width from `rect.width`
- always clip the Cairo context to the current-date bounds before drawing
- center the text vertically using the layout height, not raw Cairo extents
- keep underline drawing inside the clipped bounds
- if this ticket chooses to paint a Pango layout directly, use the `pangocairo` crate's `show_layout()` API on the existing Cairo context; do not use `pango::cairo`

Add a private helper in `canvas.rs` with this signature:

- `fn current_date_layout_spec(rect: &RectV1, current_date: &CurrentDateObjectV1) -> PangoTextLayoutSpec<'_>`

That helper should:

- build the same generated date text the widget already uses
- set `width_points` from the frame width
- preserve the stored font family, size, bold, italic, underline, and alignment
- set `wrap` to `false`
- set `ellipsize` to `gtk::pango::EllipsizeMode::End`

Do not change the current-date background or border drawing behavior in this ticket.

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/editor/canvas.rs`:

- `current_date_layout_spec_uses_the_frame_width_for_measurement`
- `current_date_layout_spec_preserves_alignment_and_style_flags`

The tests should verify:

- the helper uses the frame width, not the rendered string length, as the layout width
- the helper preserves the saved alignment
- the helper preserves underline, bold, italic, font family, and font size

## Verification

Run:

- `cargo test ui::workspace::page_layout::editor::canvas -- --nocapture`
- `cargo build`

## Completion Criteria

- Current-date preview drawing uses Pango layout width.
- Long text is clipped by the frame bounds.
- The new helper tests pass.
