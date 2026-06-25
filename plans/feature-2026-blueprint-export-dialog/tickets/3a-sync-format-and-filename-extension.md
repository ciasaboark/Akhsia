# Ticket: Sync the export filename extension

Depends on: `tickets/2a-akh-export-dialog-shell.md`

## Summary

Teach the export dialog shell to rewrite the filename extension immediately when the user changes the selected format or when the CSV config panel changes the delimited-text variant. The filename text field should keep the same base name while changing only the extension portion in the UI.

This ticket is purely about immediate filename synchronization. It does not yet add filesystem validation or export execution.

## Current Behavior

The current export dialog logic only determines the filename extension at export time. The filename text field does not update immediately when the selected format changes, and it does not respond to CSV-specific delimiter changes such as `.csv`, `.tsv`, or `.psv`.

## Desired Behavior

The export dialog shell must keep the filename extension in sync with the selected export format immediately in the UI, but it must do so by listening to the config panel’s `suffix-changed` GTK signal rather than by hard-coding any suffix rules itself.

The required behavior is:

- the active config panel emits its current suffix as soon as it is loaded
- the active config panel emits a new suffix whenever its internal format state changes
- the export dialog shell rewrites the filename field to match each emitted suffix
- the shell rewrites only the tail extension, so `foo` becomes `foo.csv` and `foo.bar.csv.tsv` becomes `foo.bar.csv.xlsx`
- the base filename stem must remain unchanged while the suffix is rewritten
- filenames without an extension must receive the correct suffix
- an empty filename field must stay empty and be left for validation to handle later
- when the filename text changes for any reason, the shell reruns validation immediately

The CSV config panel must emit a `suffix-changed` GTK signal on load and whenever its delimiter changes. The XLSX config panel must also emit the same signal on load. The shell must listen to the active panel’s signal and rewrite the filename field with the suffix string that the panel provides.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Add the filename-extension rewriting helpers used by the shell.
  2. Connect the format selector and active config panel suffix signal to the filename text field.
  3. Keep the filename stem intact when the extension changes.

- `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  1. Emit the `suffix-changed` GTK signal when the panel loads.
  2. Emit the `suffix-changed` GTK signal whenever the delimiter selection changes.
  3. Expose a helper that reports the panel’s currently preferred suffix.
  4. Keep the existing CSV option round-tripping behavior unchanged.

- `src/export/dialog.rs`
  1. Make the shell use the filename-extension helper when the export format changes.
  2. Make the shell use the same helper when the CSV panel emits a delimiter change.
  3. Keep the export callback contract unchanged for now.

### Types, Classes, and Functions

#### Create

- `rewrite_export_filename_extension` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: function
  - Visibility/export: private
  - Inputs: the current filename text and the new suffix
  - Output/return value: the rewritten filename text
  - Behavior:
    - Preserve the stem.
    - Replace or append only the suffix.
    - Leave empty input unchanged.

#### Update

- `AkhCsvExportConfigPanel` in `src/ui/blueprint/export_dialog/csv_export_config_panel/mod.rs`
  - Kind: class
  - Current signature: created in ticket 1a
  - New signature: unchanged
  - Required changes:
    1. Emit `suffix-changed` when the widget is first loaded.
    2. Emit `suffix-changed` whenever the delimiter selection changes.
    3. Keep `selected_options()` and `suggested_suffix()` working as before.
  - Behavior to preserve:
    - Defaults and validation from ticket 1a remain intact.

- `AkhXlsxExportConfigPanel` in `src/ui/blueprint/export_dialog/xlsx_export_config_panel/mod.rs`
  - Kind: class
  - Current signature: created in ticket 1b
  - New signature: unchanged
  - Required changes:
    1. Emit `suffix-changed` when the widget is first loaded.
    2. Emit `suffix-changed` again if its suggested suffix ever changes in the future.
    3. Keep the panel informational and compact.
  - Behavior to preserve:
    - The XLSX panel remains free of editable controls.

- `AkhExportDialog` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: class
  - Current signature: created in ticket 2a
  - New signature: unchanged
  - Required changes:
    1. Rewrite the filename text field when the format changes.
    2. Rewrite the filename text field when the CSV panel emits a change event.
    3. Preserve the filename stem when the extension changes.
  - Behavior to preserve:
    - The dialog still defaults to CSV and still swaps content panels.

### Tests

#### Create

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `rewrite_export_filename_extension_preserves_filename_stem`
  - Test type: unit
  - Setup:
    - Call the filename-extension helper with a normal filename.
  - Action:
    - Rewrite the extension to a different suffix.
  - Expect:
    - The stem stays the same.
    - Only the suffix changes.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Empty input stays empty.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `csv_delimiter_changes_update_the_filename_suffix`
  - Test type: unit
  - Setup:
    - Construct an `AkhExportDialog` with a CSV filename.
  - Action:
    - Change the CSV delimiter to tab and then pipe.
  - Expect:
    - The filename ends in `.tsv` for tab.
    - The filename ends in `.psv` for pipe.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Comma-delimited CSV still uses `.csv`.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `xlsx_selection_updates_the_filename_suffix`
  - Test type: unit
  - Setup:
    - Construct an `AkhExportDialog` with a CSV filename.
  - Action:
    - Switch the selected format to XLSX.
  - Expect:
    - The filename ends in `.xlsx`.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The filename stem remains unchanged.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `export_dialog_revalidates_after_filename_text_changes`
  - Test type: unit
  - Setup:
    - Construct an `AkhExportDialog` with an invalid filename state.
  - Action:
    - Rewrite the filename by selecting a different suffix or editing the field directly.
  - Expect:
    - Validation runs again immediately after the filename changes.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Folder-related validation still runs before filename existence checks.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `export_dialog_listens_to_panel_emitted_suffix_values_instead_of_hard_coding_them`
  - Test type: unit
  - Setup:
    - Construct an `AkhExportDialog` with both CSV and XLSX panels available.
  - Action:
    - Emit `.csv`, `.tsv`, `.psv`, and `.xlsx` from the active panel instances.
  - Expect:
    - The shell rewrites the filename entry from the emitted suffix string each time.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The shell does not need to know the list of suffix values ahead of time.

## Implementation Instructions

1. Add a small helper that rewrites only the filename suffix.
2. Connect the format selector and the CSV panel’s change callback to that helper.
3. Make sure the helper treats empty filename input as a no-op.
4. Make sure the shell reruns validation after any filename change.
5. Do not add validation messages or filesystem checks in this ticket.
6. Do not change the export callback contract yet.

## Acceptance Criteria

- [ ] Switching the export format updates the filename suffix immediately in the UI.
- [ ] Switching the CSV delimiter updates the filename suffix immediately in the UI.
- [ ] The filename stem remains unchanged when the suffix changes.
- [ ] Empty filename input is left unchanged.

## Out of Scope

- Do not add filesystem validation yet.
- Do not add browse-button behavior yet.
- Do not add overwrite confirmation yet.
- Do not add export execution or error handling yet.
- Do not change the export callback contract yet.
- Do not add PDF support.

# Verification

Run these checks after implementing this ticket:

1. Run the focused filename-sync tests:
   `cargo test filename_suffix`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
