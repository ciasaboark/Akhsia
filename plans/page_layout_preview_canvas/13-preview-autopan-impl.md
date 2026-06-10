# Ticket 13: Preview Autopan Implementation

## Goal
Add viewport helpers that pan the preview canvas so the focused page remains visible after mouse or keyboard navigation.

## Files To Change

- Create `src/ui/workspace/page_layout/renderer/viewer_viewport.rs`
- Modify `src/ui/workspace/page_layout/renderer/mod.rs`

## Required Functions

Create these `pub(crate)` functions in `viewer_viewport.rs`:

- `scroll_page_into_view(scroller: &gtk::ScrolledWindow, page_widget: &gtk::Widget, align_top: bool)`
- `ensure_focused_page_visible(scroller: &gtk::ScrolledWindow, focused_widget: &gtk::Widget, viewport: &PreviewViewportStateV1)`
- `scroll_page_set_into_view(scroller: &gtk::ScrolledWindow, page_set_header: &gtk::Widget, page_set_widget: &gtk::Widget)`
- `compute_scroll_target(current_x: f64, current_y: f64, widget_x: f64, widget_y: f64, widget_width: f64, widget_height: f64, viewport_width: f64, viewport_height: f64, align_top: bool) -> (f64, f64)`

## Required Behavior

- The preview shell must pan the scroller; it must not resize the window.
- `scroll_page_into_view` must scroll only enough to make the page visible.
- `ensure_focused_page_visible` must use the current zoom preset to decide whether the page should be aligned to the top or simply fully revealed.
- `scroll_page_set_into_view` must keep the page-set header and the page-set content visible.
- `compute_scroll_target` must be a pure helper that can be unit-tested without a GTK surface.

## Required Code Moves

- Add a `HashMap<PreviewPageRefV1, gtk::Widget>` or equivalent in `viewer.rs` so the preview shell can look up the tile widget for a page reference.
- After focus changes, call the viewport helper with the focused tile widget.
- Keep the page-set titles and separators in the normal scrolled content flow.

## Acceptance Criteria

- Focusing a page causes the preview canvas to pan so the page remains visible.
- The scroll logic respects the current zoom preset.
- The helper is separate from selection and keyboard focus logic.

## Verification

- Run `cargo build`

