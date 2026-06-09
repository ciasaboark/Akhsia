# Ticket 05: Preview Card Visuals Implementation

## Goal
Make the preview tiles look and feel like pages, with explicit focused and selected states, while keeping the page-number badge overlaid in the preview card.

## Files To Change

- Create `src/ui/workspace/page_layout/renderer/viewer_card.rs`
- Modify `src/ui/workspace/page_layout/renderer/mod.rs`
- Modify `src/ui/workspace/page_layout/renderer/viewer.rs`

## Required Functions

Create these `pub(crate)` functions in `viewer_card.rs`:

- `placeholder_page_tile_css_classes(is_focused: bool, is_selected: bool) -> Vec<&'static str>`
- `build_placeholder_page_tile(label: &str, tile_width_px: i32, tile_height_px: i32, is_focused: bool, is_selected: bool) -> gtk::Frame`
- `apply_placeholder_page_tile_state(tile: &gtk::Frame, is_focused: bool, is_selected: bool)`
- `install_placeholder_pulse(tile: &gtk::Frame)`

## Required Visual Rules

- The preview page should look like a square-cornered paper card.
- The page card should have a thin border and a subtle drop shadow.
- The page card background should be white by default.
- Selected pages should use a light blue background instead of white.
- Focused pages should use the stronger blue outline already used for selected widgets in the editor.
- If a page is both focused and selected, both styles should be visible.
- The page-number badge must stay in the bottom-left corner of the card.

## Required Code Moves

- Move the current placeholder page tile construction into the new card module.
- Keep the pulse animation logic with the page tile widget code.
- Update `viewer.rs` so it passes focus/selection booleans to the tile builder.

## Acceptance Criteria

- The preview tiles visually distinguish focused pages from selected pages.
- The page-number overlay stays visible and in the same place.
- The preview shell still uses placeholder cards only.

## Verification

- Run `cargo build`

