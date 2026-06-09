# Ticket 10: Preview Mouse Event Wiring

## Goal
Attach mouse gesture handling to preview tiles and route clicks through the selection helpers.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer_card.rs`
- Modify `src/ui/workspace/page_layout/renderer/viewer_selection.rs`
- Modify `src/ui/workspace/page_layout/renderer/viewer.rs`

## Required Types And Functions

Add these `pub(crate)` items in `viewer_selection.rs`:

- `enum PreviewClickActionV1 { SelectSingle, ToggleSelection, SelectRange }`
- `resolve_click_action(modifiers: gtk::gdk::ModifierType) -> PreviewClickActionV1`
- `handle_page_click(state: &Rc<RefCell<PreviewCanvasStateV1>>, clicked_page: PreviewPageRefV1, modifiers: gtk::gdk::ModifierType, ordered_pages: &[PreviewPageRefV1], refresh: &Rc<dyn Fn()>)`

## Required Behavior

- Plain click must map to `PreviewClickActionV1::SelectSingle`.
- Ctrl-click must map to `PreviewClickActionV1::ToggleSelection`.
- Shift-click must map to `PreviewClickActionV1::SelectRange`.
- Shift takes priority over ctrl if both modifiers are present.
- `handle_page_click` must call the correct helper from ticket 08, then call `refresh()` once after the state changes.

## Required Code Moves

- Add a `gtk::GestureClick` to each placeholder page tile in `viewer_card.rs` or `viewer.rs`.
- The click handler must capture the `PreviewPageRefV1` for the tile and the shared selection state.
- The handler must read the current modifier state and dispatch through `handle_page_click`.

## Acceptance Criteria

- The preview shell can click-select pages.
- Ctrl-click and shift-click are routed through the explicit helper path.
- The selection refresh callback is invoked after state changes.

## Verification

- Run `cargo build`

