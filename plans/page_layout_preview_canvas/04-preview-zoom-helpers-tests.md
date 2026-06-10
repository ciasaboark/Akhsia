# Ticket 04: Preview Zoom Helpers Tests

## Goal
Add focused unit tests for the preview zoom helper functions introduced in ticket 03.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer_zoom.rs`

## Tests To Create

Add unit tests in `viewer_zoom.rs` for:

- `fit_width_zoom_percent_uses_the_scroller_width`
- `fit_page_zoom_percent_limits_the_card_to_the_viewport`
- `fit_set_zoom_percent_uses_the_widest_page_set_row`
- `page_card_size_px_preserves_page_aspect_ratio`

## Required Test Behavior

- `fit_width_zoom_percent` should scale from the scroller width and not the shell window.
- `fit_page_zoom_percent` should choose the largest scale that keeps the page card visible.
- `fit_set_zoom_percent` should compute against the widest row across all page sets.
- `page_card_size_px` should preserve aspect ratio when scaling a page set.

## Acceptance Criteria

- The zoom helper logic is covered by isolated unit tests.
- No other preview shell code needs to change for this ticket.

## Verification

- Run `cargo test ui::workspace::page_layout::renderer::viewer_zoom`

