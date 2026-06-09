# Ticket 15: Preview Interaction Integration

## Goal
Wire the mouse selection, keyboard navigation, zoom helpers, and viewport helpers into the preview shell.

This ticket should leave the preview shell functioning end-to-end with placeholder cards, selection state, keyboard navigation, and pan/zoom behavior all wired together.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer.rs`
- Modify `src/ui/workspace/page_layout/renderer/mod.rs`
- Modify the helper modules created by tickets 08 through 14 if any final import visibility or helper exposure is needed

## Required Work

- Maintain a shared `PreviewCanvasStateV1` for viewport and selection.
- Maintain a shared ordered page list for the preview shell.
- Use the click helpers from ticket 10 for page selection.
- Use the keyboard helpers from ticket 11 for page focus movement.
- Use the viewport helpers from ticket 13 to keep the focused page visible.
- Keep page-set separators and titles in the scrolled content flow.
- Remove any temporary duplication that was needed while the pieces were being split.

## Tests To Create

Add or update a targeted preview shell test if needed to confirm:

- focus changes update the page visual state
- selection changes update the page visual state
- keyboard movement causes the viewport helper to run

## Acceptance Criteria

- The preview shell still renders placeholder page cards only.
- The preview shell supports zoom, focus, selection, and panning through the new helper modules.
- `cargo build` passes.
- `cargo test ui::workspace::page_layout::renderer::viewer_*` passes for the preview helper modules if a focused smoke test is needed.

## Verification

- Run `cargo build`
- Run `cargo test ui::workspace::page_layout::renderer::viewer_state`
- Run `cargo test ui::workspace::page_layout::renderer::viewer_zoom`
- Run `cargo test ui::workspace::page_layout::renderer::viewer_card`
- Run `cargo test ui::workspace::page_layout::renderer::viewer_selection`
- Run `cargo test ui::workspace::page_layout::renderer::viewer_navigation`
- Run `cargo test ui::workspace::page_layout::renderer::viewer_viewport`

