# Ticket 09: Preview Selection Helpers Tests

## Goal
Add unit tests for the pure page-selection helpers created in ticket 08.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer_selection.rs`

## Tests To Create

Add unit tests in `viewer_selection.rs` for:

- `select_single_page_replaces_the_selection_with_one_page`
- `toggle_page_selection_adds_and_removes_the_clicked_page`
- `select_page_range_uses_row_major_order_between_anchor_and_target`
- `clear_selection_keep_focus_removes_only_the_selected_pages`

## Required Test Behavior

- The selection helpers should update focus, selection, and anchor exactly as described in ticket 08.
- The row-major range should be validated with at least one non-trivial multi-row case.

## Acceptance Criteria

- The selection helpers are covered by isolated unit tests.
- No other preview shell code needs to change for this ticket.

## Verification

- Run `cargo test ui::workspace::page_layout::renderer::viewer_selection`

