# Move export controls into a custom titlebar

## Verification

1. Run `cargo test export_dialog`.
   - Expect the export dialog tests to pass.

2. Run `cargo build`.
   - Expect the project to build successfully.

## Summary

Refactor the export dialog shell so the close button, window title, Reveal checkbox, and Export button live in a custom titlebar area instead of the dialog footer.

The titlebar layout must appear in this order from left to right:

1. close button
2. centered window title
3. Reveal checkbox
4. Export button

The dialog body should keep the format selector, info card, config panel host, filename row, folder row, and validation label. The existing footer action row should be removed once the titlebar owns the Reveal and Export controls.

## Scope

- `src/ui/blueprint/export_dialog/export_dialog.blp`
- `src/ui/blueprint/export_dialog/mod.rs`
- `src/export/dialog.rs` if the window creation path needs to attach the new titlebar widget
- Export-dialog unit tests in `src/ui/blueprint/export_dialog/mod.rs`

## Behavior Before

- The Reveal checkbox and Export button live in the footer row.
- The dialog uses the existing content-box shell layout.
- The window titlebar is the default GTK titlebar.

## Behavior After

- The export dialog uses a custom titlebar layout.
- The close button appears on the left side of the titlebar.
- The window title is centered in the titlebar.
- The Reveal checkbox appears to the right of the title.
- The Export button appears to the right of Reveal.
- The body content keeps the current CSV/XLSX selector and config-panel layout.
- The footer action row is removed from the body once the titlebar owns those controls.

## Implementation Inventory

### Types

- `AkhExportDialogContent`
- The export dialog window wrapper type that owns the `gtk::Window`

### Blueprint Widgets

- Convert the export dialog shell blueprint root to a `Gtk.Window` or add a separate Blueprint-backed titlebar widget that is attached to the export dialog window.
- Preserve the current body layout underneath the titlebar.
- Move the `reveal_check_button` and `export_button` into the titlebar area.
- Keep the close button in the titlebar.

### Methods

- Update the export dialog window setup so the custom titlebar is attached before the window is presented.
- Update the export dialog state wiring so the Reveal checkbox and Export button continue to use the same busy, validation, and persistence behavior.
- Remove the footer-row button wiring if the footer row is deleted.

### Tests

- Update the export dialog tests so they assert the Reveal and Export controls are available in the titlebar configuration.
- Keep the existing validation, resize, and export flow tests working with the new layout.

## Implementation Instructions

1. Preserve the existing dialog behavior while moving the controls into the titlebar.
2. Use the exact button order requested in the titlebar.
3. Do not change export validation, file browsing, or overwrite behavior in this ticket.
4. Keep the body content layout unchanged unless a removal of the footer row requires a matching spacing adjustment.

## Acceptance Criteria

- [ ] The titlebar shows close, title, Reveal, and Export in that order.
- [ ] The Reveal checkbox is no longer in the footer row.
- [ ] The Export button is no longer in the footer row.
- [ ] The dialog body still shows the format selector, info card, config panel, and file fields.
- [ ] `cargo test export_dialog` passes.
- [ ] `cargo build` passes.

## Out of Scope

- Do not change export validation logic.
- Do not change the config panel widgets.
- Do not change the filename suffix logic.
- Do not change the busy spinner behavior.
- Do not change the overwrite prompt behavior.
