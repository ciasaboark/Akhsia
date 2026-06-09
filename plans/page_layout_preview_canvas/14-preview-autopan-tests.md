# Ticket 14: Preview Autopan Tests

## Goal
Add unit tests for the viewport helpers created in ticket 13.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer_viewport.rs`

## Tests To Create

Add unit tests in `viewer_viewport.rs` for:

- `compute_scroll_target_aligns_top_when_requested`
- `compute_scroll_target_only_pans_when_the_widget_is_out_of_view`
- `compute_scroll_target_keeps_the_widget_centered_enough_without_over_scrolling`

## Required Test Behavior

- The pure scroll helper should be validated with several off-screen and partially-visible cases.
- The tests should assert the numeric scroll target, not widget rendering.

## Acceptance Criteria

- The viewport helpers are covered by isolated unit tests.
- No other preview shell code needs to change for this ticket.

## Verification

- Run `cargo test ui::workspace::page_layout::renderer::viewer_viewport`

