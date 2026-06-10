# Ticket 07: Preview Foundation Integration

## Goal
Wire the state, zoom, and card helper modules together and remove the remaining inline foundation logic from `viewer.rs`.

This ticket is the first milestone verification point. It should leave the preview shell compiling and still showing the same placeholder cards, but with the foundation pieces now owned by their dedicated helper modules.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer.rs`
- Modify `src/ui/workspace/page_layout/renderer/mod.rs`
- Modify the new helper files created by tickets 01 through 06 if any import visibility needs to be adjusted

## Required Work

- Update `viewer.rs` to use `PreviewCanvasStateV1`, `PreviewViewportStateV1`, `PreviewSelectionStateV1`, and `PreviewPageRefV1`.
- Update `viewer.rs` to call `resolve_zoom_percent` and `page_card_size_px` from the new zoom helper module.
- Update `viewer.rs` to call `build_placeholder_page_tile` from the new card helper module.
- Remove any remaining duplicate type or helper definitions that were moved in tickets 01 through 06.
- Fix any import or module visibility problems introduced by the helper-module split.

## Tests To Create

Add or update a targeted preview shell test if needed to confirm:

- the preview shell still builds with the new state and helper modules wired in
- the placeholder page numbering still renders in the preview shell
- the preview shell still defaults to the custom zoom state when opened

## Acceptance Criteria

- The foundation helper modules are all wired into the preview shell.
- `viewer.rs` is thinner than before and no longer owns the moved foundation logic.
- `cargo build` passes.
- `cargo test ui::workspace::page_layout::renderer::viewer_state` passes.

## Verification

- Run `cargo build`
- Run `cargo test ui::workspace::page_layout::renderer::viewer_state`

