# Resize export dialog on config notifications

## Verification

1. Run `cargo test export_dialog`.
   - Expect the export dialog tests to pass.

2. Run `cargo build`.
   - Expect the project to build successfully.

## Summary

Request an export dialog resize whenever the active configuration panel emits a change notification.

The dialog shell should not try to infer whether a config change affects height. Treat any notification from the active config panel as a potential layout change and queue a resize after the shell updates its in-memory state and validation.

## Scope

- `src/ui/blueprint/export_dialog/mod.rs`
- `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
- `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
- `src/ui/blueprint/export_dialog/export_dialog.blp` if a template padding or host container adjustment is needed to support the resize behavior
- Export-dialog unit tests in `src/ui/blueprint/export_dialog/mod.rs`

## Behavior Before

- The dialog already resizes when the active format changes or inline validation rows appear and disappear.
- The dialog does not reliably request a resize when a config panel emits a change notification that can alter its height.

## Behavior After

- The export dialog requests a resize whenever the active config panel emits a settings change notification.
- The export dialog requests a resize whenever the active config panel emits a validity change notification.
- The export dialog still requests a resize when the format changes and when validation rows are shown or hidden.
- The shell continues to treat the config panels as the source of truth for their own layout and validity state.

## Implementation Inventory

### Types

- `AkhExportDialog`
- `AkhCsvExportConfigPanel`
- `AkhXlsxExportConfigPanel`

### Methods

- Update `AkhExportDialog::install_state_handlers` so the active panel's `connect_settings_changed` closure also calls `queue_resize_to_content()`.
- Update `AkhExportDialog::install_validity_handlers` so the active panel's `connect_validity_changed` closure also calls `queue_resize_to_content()`.
- Keep `AkhExportDialog::install_format_handlers` resizing after format swaps.
- If needed, update `AkhExportDialogContent::queue_resize_to_content` so it remains the single place that resets the default size and queues GTK resize negotiation.

### Tests

- Update the export-dialog test coverage in `src/ui/blueprint/export_dialog/mod.rs` to assert that config-panel notifications cause the dialog to reset its default size after the layout may have changed.
- Keep the existing resize test that covers validation-row visibility changes.

## Implementation Instructions

1. Add resize requests to the active panel notification handlers.
2. Do not add layout-specific heuristics in the shell.
3. Keep the resize request centralized in the existing `queue_resize_to_content` helper.
4. Update or add tests so the resize behavior is mechanically verified.

## Acceptance Criteria

- [x] Changing a CSV config option requests a dialog resize.
- [x] Changing an XLSX config option requests a dialog resize.
- [x] Changing CSV custom-delimiter validity requests a dialog resize.
- [x] The dialog still resizes after the active format changes.
- [x] `cargo test export_dialog` passes.
- [x] `cargo build` passes.

## Out of Scope

- Do not change the export file format logic.
- Do not change validation rules.
- Do not change the busy spinner behavior.
- Do not change the overwrite prompt behavior.
- Do not introduce new config-panel state fields unless they are required to trigger the resize notification.
