# Ticket 08: Preview Selection Helpers Implementation

## Goal
Add pure page-selection helpers for click, ctrl-click, shift-click, and esc behavior.

## Files To Change

- Create `src/ui/workspace/page_layout/renderer/viewer_selection.rs`
- Modify `src/ui/workspace/page_layout/renderer/mod.rs`

## Required Functions

Create these `pub(crate)` functions in `viewer_selection.rs`:

- `ordered_page_index(ordered_pages: &[PreviewPageRefV1], page: &PreviewPageRefV1) -> Option<usize>`
- `select_single_page(state: &mut PreviewCanvasStateV1, clicked_page: PreviewPageRefV1)`
- `toggle_page_selection(state: &mut PreviewCanvasStateV1, clicked_page: PreviewPageRefV1)`
- `select_page_range(state: &mut PreviewCanvasStateV1, anchor: &PreviewPageRefV1, target: &PreviewPageRefV1, ordered_pages: &[PreviewPageRefV1])`
- `clear_selection_keep_focus(state: &mut PreviewCanvasStateV1)`

## Required Behavior

- `select_single_page` must clear any prior selection, select only the clicked page, set focus to the clicked page, and set the selection anchor to the clicked page.
- `toggle_page_selection` must add the clicked page if it is not selected, or remove it if it is already selected.
- `toggle_page_selection` must leave focus on the clicked page and must update the selection anchor to the clicked page.
- `select_page_range` must include every page between the anchor and target in row-major rendered order.
- `select_page_range` must work even when the anchor comes after the target in the ordered list.
- `clear_selection_keep_focus` must empty `selected_pages` and clear `selection_anchor` but must leave `focused_page` unchanged.

## Required Code Moves

- Keep this ticket pure and avoid GTK signal wiring here.
- Use the state types from ticket 01.

## Acceptance Criteria

- The pure selection helpers behave deterministically.
- The row-major range logic is explicit and testable.
- The selection helpers do not depend on GTK event handlers yet.

## Verification

- Run `cargo build`

