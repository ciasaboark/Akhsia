# Ticket 11: Preview Keyboard Navigation Implementation

## Goal
Add row-major keyboard navigation helpers for pages and page sets.

## Files To Change

- Create `src/ui/workspace/page_layout/renderer/viewer_navigation.rs`
- Modify `src/ui/workspace/page_layout/renderer/mod.rs`

## Required Types And Functions

Create these `pub(crate)` items in `viewer_navigation.rs`:

- `enum PreviewNavigationDirectionV1 { Left, Right, Up, Down, PageUp, PageDown }`
- `build_rendered_page_order(page_sets: &[PageSetSummary], report_title: &str) -> Vec<PreviewPageRefV1>`
- `move_focus_by_direction(state: &mut PreviewCanvasStateV1, direction: PreviewNavigationDirectionV1, ordered_pages: &[PreviewPageRefV1]) -> Option<PreviewPageRefV1>`
- `install_preview_key_controller(scroller: &gtk::ScrolledWindow, state: Rc<RefCell<PreviewCanvasStateV1>>, ordered_pages: Rc<Vec<PreviewPageRefV1>>, refresh: Rc<dyn Fn()>)`

## Required Behavior

- `build_rendered_page_order` must return pages in the same row-major order used by the preview shell.
- `move_focus_by_direction` must update `focused_page` without clearing `selected_pages`.
- Left and right must move within the current row when possible.
- Up and down must move to the nearest page in the adjacent row.
- Page Up and Page Down must move between page sets.
- If navigation cannot move in the requested direction, the function must return `None` and leave the current focus unchanged.

## Required Code Moves

- Build one ordered page list for the entire preview shell.
- Attach a key controller to the preview shell or scroller.
- Dispatch key presses to `move_focus_by_direction`.
- Call the existing preview refresh closure after focus changes.

## Acceptance Criteria

- Keyboard focus can move through the preview pages.
- Page-set changes are handled by Page Up / Page Down.
- The focused page remains separate from selection state.

## Verification

- Run `cargo build`

