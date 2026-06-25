# Ticket: Build the XLSX export config panel

Depends on: `tickets/1a-csv-export-config-panel.md`

## Summary

Create a reusable Blueprint-backed widget for the XLSX export configuration panel. The current export dialog has no reusable XLSX panel, so the future export dialog shell cannot swap between formats cleanly without another widget abstraction.

This ticket creates the XLSX panel as a lightweight companion to the CSV panel. It does not add PDF support and it does not add new XLSX export options beyond the explanatory content needed to fit the shell layout.

## Current Behavior

There is no dedicated XLSX config panel widget under `src/ui/blueprint/export_dialog/`. The current export dialog only exposes XLSX through inline ad-hoc GTK code in `src/export/dialog.rs`.

## Desired Behavior

Create a reusable `AkhXlsxExportConfigPanel` widget under `src/ui/blueprint/export_dialog/` that renders the XLSX configuration area as a Blueprint-backed widget.

The widget must:

- show a concise explanatory message that XLSX is the spreadsheet-oriented export format
- keep the panel visually consistent with the CSV config panel and the later export dialog shell
- expose a simple `new()` constructor so the shell can insert the widget into a format-specific stack
- keep the panel height compact so the shell can resize around it cleanly when XLSX is selected
- emit a `suffix-changed` GTK signal when the panel is first loaded
- emit the signal immediately after the widget finishes loading so the shell can set the initial filename suffix without guessing
- emit the same `suffix-changed` GTK signal if future XLSX options ever change the suggested suffix
- include the new suffix string in the signal payload, even if the current value is always `.xlsx`

The XLSX panel does not need any user-editable controls in this ticket.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Add the XLSX config panel submodule to the export-dialog Blueprint module tree.
  2. Re-export the XLSX config panel widget for the later shell ticket.

- `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  1. Define the `AkhXlsxExportConfigPanel` Blueprint-backed widget wrapper.
  2. Add helper accessors for the explanatory text if that makes the widget easier to test.
  3. Keep the widget intentionally minimal because XLSX has no format options yet.

- `src/ui/blueprint/export_dialog/xlsx_export_config_panel/xlsx_export_config_panel.blp`
  1. Lay out the XLSX explanation card or label content.
  2. Keep the content visually aligned with the CSV panel so the future format swap looks intentional.
  3. Avoid introducing any editable export controls in this ticket.

### Types, Classes, and Functions

#### Create

- `AkhXlsxExportConfigPanelContent` in `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Kind: class
  - Visibility/export: private
  - Behavior:
    - Own the Blueprint template for the XLSX config panel.
    - Render the explanatory XLSX copy and any supporting decorative layout.

- `AkhXlsxExportConfigPanel` in `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Kind: class
  - Visibility/export: exported
  - Behavior:
    - Wrap the Blueprint content widget.
    - Provide a `new()` constructor for the export dialog shell.
    - Expose the explanatory text if a test needs to assert the widget content.
    - Emit a `suffix-changed` GTK signal on initial load and on any later suffix change.
    - Carry the new suffix string in the `suffix-changed` signal payload.

### Tests

#### Create

- Test file: `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Test name: `xlsx_export_config_panel_builds_with_expected_explanatory_text`
  - Test type: unit
  - Setup:
    - Construct a new `AkhXlsxExportConfigPanel`.
  - Action:
    - Read the explanatory text exposed by the widget.
  - Expect:
    - The text describes XLSX as the spreadsheet-oriented export format.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - No existing behavior; this is the initial widget contract test.

- Test file: `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Test name: `xlsx_export_config_panel_does_not_expose_editable_controls`
  - Test type: unit
  - Setup:
    - Construct a new `AkhXlsxExportConfigPanel`.
  - Action:
    - Inspect the widget for editable export controls.
  - Expect:
    - The panel contains no user-editable configuration controls yet.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The panel remains a compact informational area.

- Test file: `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Test name: `xlsx_export_config_panel_emits_suffix_changed_on_load`
  - Test type: unit
  - Setup:
    - Construct a new `AkhXlsxExportConfigPanel`.
  - Action:
    - Observe the `suffix-changed` signal when the widget is first loaded.
  - Expect:
    - The widget emits `.xlsx` on load.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The panel remains informational only.

## Implementation Instructions

1. Mirror the Blueprint organization used by the CSV panel so the later shell can treat both widgets uniformly.
2. Keep the XLSX widget minimal and informational only.
3. Do not add placeholder controls that pretend to be configurable XLSX options.
4. Keep the widget small enough that the later shell can resize down when the XLSX format is selected.
5. Reuse the same `src/ui/blueprint/export_dialog/` module tree established by the CSV panel ticket.

## Acceptance Criteria

- [ ] A new `AkhXlsxExportConfigPanel` widget exists under `src/ui/blueprint/export_dialog/`.
- [ ] The widget renders a concise XLSX explanation area.
- [ ] The widget exposes no editable XLSX options in this ticket.
- [ ] The widget compiles and its tests pass.

## Out of Scope

- Do not add PDF support.
- Do not add XLSX-specific controls yet.
- Do not build the export dialog shell yet.
- Do not change the actual export pipeline.
- Do not change the CSV panel from the previous ticket except for shared module wiring.

# Verification

Run these checks after implementing this ticket:

1. Run the focused XLSX panel tests:
   `cargo test xlsx_export_config_panel`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
