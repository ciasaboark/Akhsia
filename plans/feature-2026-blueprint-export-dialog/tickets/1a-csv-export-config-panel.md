# Ticket: Build the CSV export config panel

Depends on: None

## Summary

Create a reusable Blueprint-backed widget for the CSV export configuration controls. The current export dialog builds these controls inline inside `src/export/dialog.rs`; this ticket extracts that UI into its own widget so the later export dialog shell can swap it in and out without rebuilding the layout by hand.

The new widget must model the current CSV export options exactly: delimiter selection, the headers toggle, and the quote-style selector. It must also emit the current preferred filename extension as a GTK signal so later tickets can update the filename field without the shell knowing any suffix rules.

## Current Behavior

The CSV export controls are hard-coded inline in `src/export/dialog.rs`. That code cannot be reused by a Blueprint-backed shell, and the controls are not encapsulated as a widget that can be swapped independently of the rest of the export dialog.

## Desired Behavior

Create a reusable `AkhCsvExportConfigPanel` widget under `src/ui/blueprint/export_dialog/` that renders the current CSV configuration UI as a Blueprint-backed widget.

The widget must:

- default to comma-delimited CSV output
- allow switching between comma, tab, pipe, and custom single-byte delimiters
- keep the headers checkbox checked by default
- default the quote-style selector to the current `CsvExportOptions::default()` value
- expose the current CSV settings as a `CsvExportOptions` value
- expose the current preferred filename extension suffix as one of `.csv`, `.tsv`, or `.psv`
- return `.csv` when the user selects `Comma`
- return `.tsv` when the user selects `Tab`
- return `.psv` when the user selects `Pipe`
- return `.csv` when the user selects a custom delimiter
- emit a `suffix-changed` GTK signal when the panel is first loaded
- emit the signal immediately after the widget finishes loading so the shell can set the initial filename suffix without guessing
- emit the same `suffix-changed` GTK signal whenever the delimiter selection changes
- include the newly selected suffix string in the signal payload

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Add the `export_dialog` Blueprint module to the public Blueprint module tree.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Create the export-dialog Blueprint module shell.
  2. Re-export the CSV export config panel widget from this module.
  3. Keep the module layout ready for the XLSX panel that arrives in the next ticket.

- `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  1. Define the `AkhCsvExportConfigPanel` Blueprint-backed widget wrapper.
  2. Add helpers for reading and writing the current CSV options.
  3. Emit the `suffix-changed` GTK signal whenever the delimiter selection changes and when the widget first loads.

- `src/ui/blueprint/export_dialog/csv_export_config_panel/csv_export_config_panel.blp`
  1. Lay out the CSV delimiter controls, headers checkbox, and quote-style selector.
  2. Use theme-aware styling for selected controls instead of hard-coding colors.
  3. Keep the widget content compact enough that the later shell can place it in a swappable center panel.

### Types, Classes, and Functions

#### Create

- `AkhCsvExportConfigPanelContent` in `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Kind: class
  - Visibility/export: private
  - Behavior:
    - Own the Blueprint template for the CSV config panel.
    - Bind the delimiter buttons, headers checkbox, quote-style selector, and change callback plumbing.

- `AkhCsvExportConfigPanel` in `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Kind: class
  - Visibility/export: exported
  - Behavior:
    - Wrap the Blueprint content widget.
    - Provide methods to read and write the current `CsvExportOptions`.
    - Provide a method that returns the currently preferred filename suffix.
    - Emit a `suffix-changed` GTK signal on initial load and on every delimiter change.
    - Carry the new suffix string in the `suffix-changed` signal payload.

#### Update

- `CsvExportOptions` in `src/export/csv/options.rs`
  - Kind: struct
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. No structural changes required.
    2. The new panel must round-trip its state through this type.
  - Behavior to preserve:
    - Default delimiter remains comma.
    - Headers remain enabled by default.

### Tests

#### Create

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Test name: `csv_export_config_panel_defaults_to_comma_headers_and_necessary_quote_style`
  - Test type: unit
  - Setup:
    - Construct a new `AkhCsvExportConfigPanel`.
  - Action:
    - Read the panel’s exported CSV options.
  - Expect:
    - The delimiter is comma.
    - Headers are enabled.
    - The quote style matches the default CSV quote style.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - No existing behavior; this is the initial widget contract test.

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Test name: `csv_export_config_panel_returns_tsv_and_psv_suffixes_for_tab_and_pipe_delimiters`
  - Test type: unit
  - Setup:
    - Construct a new `AkhCsvExportConfigPanel`.
  - Action:
    - Select the tab delimiter and read the preferred suffix.
    - Select the pipe delimiter and read the preferred suffix.
  - Expect:
    - Tab selection reports `.tsv`.
    - Pipe selection reports `.psv`.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The default suffix for comma-delimited output remains `.csv`.

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Test name: `csv_export_config_panel_returns_csv_suffix_for_comma_and_custom_delimiters`
  - Test type: unit
  - Setup:
    - Construct a new `AkhCsvExportConfigPanel`.
  - Action:
    - Select the comma delimiter and read the preferred suffix.
    - Select the custom delimiter option and read the preferred suffix.
  - Expect:
    - Comma selection reports `.csv`.
    - Custom delimiter selection also reports `.csv`.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The panel still validates custom single-byte delimiters before returning options.

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Test name: `csv_export_config_panel_emits_suffix_changed_on_load_and_delimiter_changes`
  - Test type: unit
  - Setup:
    - Construct a new `AkhCsvExportConfigPanel`.
  - Action:
    - Observe the `suffix-changed` signal when the widget is first loaded.
    - Change the delimiter selection to tab and pipe.
  - Expect:
    - The widget emits `.csv` on load.
    - The widget emits `.tsv` after tab is selected.
    - The widget emits `.psv` after pipe is selected.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The suffix signal still reports `.csv` for comma and custom delimiters.

- Test file: `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Test name: `csv_export_config_panel_rejects_empty_custom_delimiters`
  - Test type: unit
  - Setup:
    - Construct a new `AkhCsvExportConfigPanel`.
  - Action:
    - Select the custom delimiter option and leave the delimiter entry empty.
  - Expect:
    - Reading the panel options returns a validation error instead of silently falling back.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Valid single-byte custom delimiters still round-trip successfully.

## Implementation Instructions

1. Move the current CSV control set out of `src/export/dialog.rs` and into `src/ui/blueprint/export_dialog/csv_export_config_panel/`.
2. Mirror the current CSV UI behavior exactly: delimiter choice, headers toggle, and quote-style selector.
3. Keep the panel self-contained so later tickets can insert it into a stack or swap it out without re-creating the controls.
4. Add a small options-changed hook so later tickets can refresh the filename suffix immediately when the user changes a CSV setting.
5. Use the existing `CsvExportOptions` and `CsvQuoteStyle` types when converting panel state to export options.
6. Preserve the current CSV defaults and do not add any PDF behavior in this ticket.

## Acceptance Criteria

- [ ] A new `AkhCsvExportConfigPanel` widget exists under `src/ui/blueprint/export_dialog/`.
- [ ] The widget exposes the current CSV settings as `CsvExportOptions`.
- [ ] The widget reports `.csv`, `.tsv`, or `.psv` as the preferred suffix based on the selected delimiter.
- [ ] Comma and custom CSV delimiters both report `.csv` as the preferred suffix.
- [ ] Empty custom delimiters return a validation error.
- [ ] The widget compiles and its tests pass.

## Out of Scope

- Do not build the XLSX panel yet.
- Do not build the export dialog shell yet.
- Do not change the actual export pipeline.
- Do not add PDF support.
- Do not change the app’s export behavior outside the new widget.

# Verification

Run these checks after implementing this ticket:

1. Run the focused CSV panel tests:
   `cargo test csv_export_config_panel`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
