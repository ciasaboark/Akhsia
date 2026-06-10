# Ticket 12: Preview Keyboard Navigation Tests

## Goal
Add unit tests for the keyboard navigation helpers created in ticket 11.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer_navigation.rs`

## Tests To Create

Add unit tests in `viewer_navigation.rs` for:

- `build_rendered_page_order_returns_pages_in_row_major_order`
- `move_focus_by_direction_moves_left_and_right_within_the_row`
- `move_focus_by_direction_moves_page_up_and_page_down_between_page_sets`

## Required Test Behavior

- Row-major order must be explicit in the test data.
- Navigation must be validated across at least two rows and at least two page sets.

## Acceptance Criteria

- The navigation helpers are covered by isolated unit tests.
- No other preview shell code needs to change for this ticket.

## Verification

- Run `cargo test ui::workspace::page_layout::renderer::viewer_navigation`

