# Ticket 03: Preview Zoom Helpers Implementation

## Goal
Move the zoom math and page-card sizing helpers out of `viewer.rs` into a dedicated helper module so the preview shell only orchestrates state and widget layout.

## Files To Change

- Create `src/ui/workspace/page_layout/renderer/viewer_zoom.rs`
- Modify `src/ui/workspace/page_layout/renderer/mod.rs`
- Modify `src/ui/workspace/page_layout/renderer/viewer.rs`

## Required Functions

Create these `pub(crate)` functions in `viewer_zoom.rs`:

- `resolve_zoom_percent(scroller: &gtk::ScrolledWindow, page_sets: &[PageSetSummary], report_title: &str, viewport: &PreviewViewportStateV1) -> f64`
- `fit_width_zoom_percent(scroller: &gtk::ScrolledWindow) -> f64`
- `fit_page_zoom_percent(scroller: &gtk::ScrolledWindow, page_sets: &[PageSetSummary]) -> f64`
- `fit_set_zoom_percent(scroller: &gtk::ScrolledWindow, page_sets: &[PageSetSummary], report_title: &str) -> f64`
- `page_card_size_px(page_set: &PageSetSummary, zoom_percent: f64) -> (i32, i32)`

## Required Behavior

- `resolve_zoom_percent` must read `viewport.zoom_preset` and `viewport.custom_zoom_percent`.
- `Custom` zoom must clamp to the existing minimum and maximum preview zoom bounds.
- `Fit Width` must scale page cards so one page card spans the preview shell width.
- `Fit Page` must scale page cards so the whole card fits in the preview shell as much as possible while preserving aspect ratio.
- `Fit Set` must scale page cards so the widest page-set row fits the preview shell width.
- `page_card_size_px` must preserve the page-set aspect ratio.

## Required Code Moves

- Move the current zoom-resolution and page-card sizing helpers out of `viewer.rs`.
- Keep the page-set header and separator layout logic in `viewer.rs`; only move the zoom and card-size math.
- Update `viewer.rs` so it calls the new helper module instead of defining those functions inline.

## Acceptance Criteria

- `viewer.rs` no longer owns the zoom math.
- The zoom presets still behave the same from the user perspective.
- The preview shell still only scales page cards and does not resize the window.

## Verification

- Run `cargo build`

