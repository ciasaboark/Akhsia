# Ticket 18: Make keyboard row navigation match the preview grid width

## Goal

Fix the keyboard navigation logic so Up and Down move by the same number of tiles as the preview grid. The preview grid currently renders five pages per row, so keyboard row navigation must also use five pages per row.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer_navigation.rs`
- Add or update tests in `src/ui/workspace/page_layout/renderer/viewer_navigation.rs`

## Required Types And Functions

Update the navigation helper constants and functions so they match the visible preview grid:

- change `const PAGE_TILES_PER_ROW: usize = 2;` to `const PAGE_TILES_PER_ROW: usize = 5;`
- keep `PreviewNavigationDirectionV1` unchanged
- keep `move_focus_by_direction(...)` unchanged in signature
- keep left/right navigation behavior unchanged
- keep PageUp/PageDown behavior unchanged for this ticket
- ensure `find_row_width(...)` returns the preview grid row width used by the current UI

The Up and Down branches in `move_focus_by_direction(...)` must use that five-tile row width.

## Tests To Add

Add regression tests named:

- `move_focus_by_direction_up_moves_by_five_tiles`
- `move_focus_by_direction_down_moves_by_five_tiles`

Use a 10-page ordered list so the test can prove row movement across a five-column grid:
- place focus on page index 7 and verify Up moves focus to page index 2
- place focus on page index 2 and verify Down moves focus back to page index 7

Also add one boundary test named:

- `move_focus_by_direction_returns_none_when_row_navigation_is_not_possible`

That test must verify:
- Up from the first row returns `None`
- Down from the last row returns `None`

## Verification

Run:

- `cargo build`
- `cargo test ui::workspace::page_layout::renderer::viewer_navigation`
