# Ticket 06: Preview Card Visuals Tests

## Goal
Add focused and selected state tests for the preview card helper module created in ticket 05.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer_card.rs`

## Tests To Create

Add unit tests in `viewer_card.rs` for:

- `placeholder_page_tile_css_classes_returns_expected_state_classes`
- `apply_placeholder_page_tile_state_adds_and_removes_focus_and_selection_classes`

## Required Test Behavior

- The helper should expose the correct CSS class set for focused, selected, and combined states.
- The apply helper should add and remove the right classes when the state changes.

## Acceptance Criteria

- The preview card helper has isolated unit coverage.
- No other preview shell code needs to change for this ticket.

## Verification

- Run `cargo test ui::workspace::page_layout::renderer::viewer_card`

