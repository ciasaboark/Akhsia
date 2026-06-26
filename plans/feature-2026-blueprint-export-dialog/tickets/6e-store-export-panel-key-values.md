# Ticket: Store export panel settings as typed key/value data

Depends on: `tickets/6d-persist-export-dialog-settings.md`

## Summary

Replace the export panel settings model with a typed key/value store so the export dialog shell does not need to know the shape of the CSV, XLSX, or future export panel options. Each config panel must own its option keys, read its own saved values, fall back to its own defaults when values are missing or invalid, and emit updates as typed key/value changes.

The export dialog shell must only store and forward these key/value maps. It must not interpret format-specific option names or option semantics beyond routing the active panel’s stored state to the correct panel.

## Current Behavior

The export dialog flow is still structured around the current concrete CSV/XLSX panel option types. That means the shell and related plumbing know too much about the shape of the config panel data, which makes it harder to add new export panels and to keep each panel self-contained.

## Desired Behavior

The export dialog state model must work like this:

1. Each config panel defines its own set of option keys.
2. Each config panel stores its options as a typed key/value map, not as a shell-owned concrete struct.
3. The shell passes the saved key/value map to the active panel when the dialog opens.
4. The panel applies any present, valid values.
5. The panel falls back to its own built-in defaults for missing or invalid values.
6. The panel emits a typed key/value update whenever the user changes one of its controls.
7. The shell updates its in-memory copy of the active panel’s key/value map from the emitted update.
8. When the user clicks `Export`, the shell writes the current in-memory key/value maps back to settings before starting the export.

The key/value representation must support at least these value kinds:

- boolean
- string
- integer
- floating-point
- optional string

The shell must not inspect individual CSV or XLSX option names. It may store the active panel’s opaque key/value map and swap that map when the active format changes, but it must not contain format-specific parsing or defaulting logic.

## Implementation Inventory

### Files to Change

- `src/app_settings.rs`
  1. Add export-dialog settings storage for the last selected export format, the last reveal checkbox state, the last export folder, and typed key/value maps for the export panels.
  2. Add a typed value enum suitable for booleans, strings, integers, floats, and optional strings.
  3. Keep the existing settings loading and persistence flow intact.

- `src/ui/blueprint/export_dialog/csv_export_config_panel/*`
  1. Replace direct shell-facing CSV option structs with a typed key/value state object owned by the panel.
  2. Add logic to load saved key/value values, apply defaults when values are missing or invalid, and emit updated key/value state when controls change.
  3. Preserve the current delimiter, header, quote-style, encoding, and BOM behavior.

- `src/ui/blueprint/export_dialog/xlsx_export_config_panel/*`
  1. Replace direct shell-facing XLSX option structs with a typed key/value state object owned by the panel.
  2. Add logic to load saved key/value values, apply defaults when values are missing or invalid, and emit updated key/value state when controls change.
  3. Preserve the current autofit, formatting, and data-type behavior.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Store the active panel’s key/value map without interpreting the individual keys.
  2. Pass the stored map into the active panel when the dialog opens.
  3. Replace the stored map when the active panel emits a key/value update.

- `src/export/dialog.rs`
  1. Read the saved export-dialog settings when the dialog opens.
  2. Persist the current key/value maps on `Export` before export work begins.
  3. Keep the existing validation, overwrite, reveal, and spinner flows unchanged except for using the new settings model.

### Types, Classes, and Functions

#### Create

- `ExportSettingValue` in `src/app_settings.rs`
  - Kind: enum
  - Signature: a typed value container for panel settings
  - Visibility/export: crate-visible
  - Inputs: boolean, string, integer, float, optional string
  - Output/return value: a single typed setting value
  - Behavior:
    - Represents one key/value item from a config panel.
    - Preserves the difference between missing values and invalid values at panel load time.
  - Errors/exceptions:
    - Must not throw.
  - Usage:
    - Stored inside export-dialog settings maps.

- `ExportPanelSettings` in `src/app_settings.rs`
  - Kind: struct or enum container
  - Signature: a map-like settings container for one export panel
  - Visibility/export: crate-visible
  - Inputs: string keys mapped to `ExportSettingValue`
  - Output/return value: one panel’s settings map
  - Behavior:
    - Stores only the options for one panel.
    - Allows panels to read missing keys and apply their own defaults.
  - Errors/exceptions:
    - Must not throw.
  - Usage:
    - Persisted in `AppSettings` and routed to the active panel.

#### Update

- `AppSettings` in `src/app_settings.rs`
  - Kind: struct
  - Current signature: top-level persisted settings tree with `files`, `reports`, `view`, and `desktop_integration`
  - New signature: add export-dialog settings fields
  - Required changes:
    1. Add export-dialog state storage under the persisted settings tree.
    2. Keep serde defaulting compatible with older preference files.
    3. Preserve existing settings fields unchanged.

- `AkhCsvExportConfigPanel` in `src/ui/blueprint/export_dialog/csv_export_config_panel`
  - Kind: component
  - Current signature: Blueprint-backed CSV config panel
  - New signature: unchanged externally, but its internal state should be keyed settings data
  - Required changes:
    1. Load from a panel-specific key/value map.
    2. Emit a panel-specific key/value map whenever user input changes.
    3. Continue using its own defaults when keys are missing or invalid.

- `AkhXlsxExportConfigPanel` in `src/ui/blueprint/export_dialog/xlsx_export_config_panel`
  - Kind: component
  - Current signature: Blueprint-backed XLSX config panel
  - New signature: unchanged externally, but its internal state should be keyed settings data
  - Required changes:
    1. Load from a panel-specific key/value map.
    2. Emit a panel-specific key/value map whenever user input changes.
    3. Continue using its own defaults when keys are missing or invalid.

### Tests

#### Update

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Existing test name: locate the existing CSV panel state tests by searching for the delimiter and suffix tests
  - New test name: unchanged or expanded with typed-key-value coverage
  - Test type: unit
  - Required changes:
    1. Add coverage for missing keys falling back to defaults.
    2. Add coverage for invalid values falling back to defaults.
    3. Add coverage for emitting a key/value update when the user changes a control.
  - Expect:
    - The panel owns its own schema and defaults.

- Test file: `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Existing test name: locate the existing XLSX panel tests by searching for the option toggle tests
  - New test name: unchanged or expanded with typed-key-value coverage
  - Test type: unit
  - Required changes:
    1. Add coverage for missing keys falling back to defaults.
    2. Add coverage for invalid values falling back to defaults.
    3. Add coverage for emitting a key/value update when the user changes a control.
  - Expect:
    - The panel owns its own schema and defaults.

## Implementation Instructions

1. Add a typed value enum and a panel settings container to the app settings layer.
2. Update the export config panels so they own their own key/value schema and defaults.
3. Make the panels emit typed key/value updates when controls change.
4. Make the export dialog shell store the active panel map without interpreting individual keys.
5. Persist the maps when `Export` is clicked, before export execution begins.
6. Do not move format-specific option knowledge into the shell.

## Acceptance Criteria

- [x] CSV and XLSX panels load their saved values from typed key/value maps.
- [x] Missing or invalid saved values fall back to panel defaults.
- [x] The export dialog shell does not know the shape of the CSV or XLSX option fields.
- [x] Panel changes update the in-memory settings map while the dialog is open.
- [x] Clicking `Export` writes the current settings back before export execution starts.

## Out of Scope

- Do not change export validation rules.
- Do not change overwrite or reveal behavior.
- Do not change spinner behavior.
- Do not add new export formats.
- Do not redesign the panel layouts.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted export panel tests:
   `cargo test export_dialog`
   - Expect the panel state tests to pass and the command to exit successfully.

2. Run the full project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
