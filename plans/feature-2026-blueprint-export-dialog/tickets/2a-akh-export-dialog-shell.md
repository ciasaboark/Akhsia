# Ticket: Build the export dialog shell

Depends on: `tickets/1a-csv-export-config-panel.md`, `tickets/1b-xlsx-export-config-panel.md`, `tickets/1c-csv-export-config-panel-layout.md`

## Summary

Replace the current inline export window construction in `src/export/dialog.rs` with a reusable Blueprint-backed `AkhExportDialog` shell. The shell must own the dialog window, the format selector, the format-specific info pane, the swappable config panel host, the filename and folder rows, and the footer action buttons.

This ticket does not yet change the export pipeline itself. It builds the reusable window shell, makes CSV the default format, and keeps the info/config panels in sync when the user changes the selected format.

## Current Behavior

`show_export_options_dialog()` in `src/export/dialog.rs` builds a one-off GTK window inline. The dialog stores CSV controls in one place, XLSX controls in another, and uses a separate save dialog for the file path. There is no reusable shell widget that can swap the format-specific content panes or resize around them.

## Desired Behavior

Create an `AkhExportDialog` window wrapper backed by a Blueprint content widget under `src/ui/blueprint/export_dialog/`.

The shell must:

- default to CSV when it opens
- show the CSV config panel from ticket `1a` by default
- switch to the XLSX config panel from ticket `1b` when the user selects XLSX
- update the left-hand info pane to match the selected format
- keep the filename and folder rows at the bottom of the dialog
- keep the footer buttons at the bottom of the dialog
- resize the window whenever the active format panel changes so the dialog stays wrapped to the visible content
- listen to the active config panel immediately after it is inserted so the first emitted suffix updates the filename field on load
- connect to the active config panel’s `suffix-changed` GTK signal and rewrite the filename field whenever the signal fires
- disconnect the old panel’s suffix signal and connect the new panel’s suffix signal whenever the active format changes
- rely on each config panel to emit its own current suffix as soon as it is loaded so the shell never needs to hard-code suffix values

The shell may still call the existing accept callback when the Export button is clicked, but it must now gather the selected filename, folder, and format from the new Blueprint-backed layout instead of from the old inline code path.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Add the `export_dialog` Blueprint module to the public Blueprint module tree.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Create the export-dialog shell module.
  2. Re-export the CSV and XLSX config panels.
  3. Define the reusable `AkhExportDialog` wrapper.

- `src/ui/blueprint/export_dialog/export_dialog.blp`
  1. Lay out the shell window body using the plan’s reference design.
  2. Add the top format selector, left info card, center config stack, filename/path rows, and footer buttons.
  3. Wire the child widget IDs so the wrapper can swap panels and trigger resize updates.

- `src/export/dialog.rs`
  1. Replace the inline GTK export window with the new `AkhExportDialog` wrapper.
  2. Remove the old separate save-dialog flow because the shell now owns the filename and folder rows.
  3. Keep the public `show_export_options_dialog()` entry point so the rest of the app does not need a new call site yet.

### Types, Classes, and Functions

#### Create

- `AkhExportDialogContent` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: class
  - Visibility/export: private
  - Behavior:
    - Own the Blueprint template for the export shell content.
    - Host the swappable format selector, info pane, config stack, and footer controls.

- `AkhExportDialog` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: class
  - Visibility/export: exported
  - Behavior:
    - Own the `gtk::Window` for the export flow.
    - Default to CSV on open.
    - Swap the info and config panes when the selected format changes.
    - Resize the window after each format swap.
    - Listen to the active config panel’s `suffix-changed` signal and rewrite the filename field from the emitted suffix.
    - Treat the active config panel as the source of truth for the suffix value.

#### Update

- `show_export_options_dialog()` in `src/export/dialog.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Instantiate `AkhExportDialog` instead of building the window inline.
    2. Keep the current accept callback path intact for now.
    3. Stop creating the old separate save dialog.
  - Behavior to preserve:
    - The dialog still opens modally from the export command.

### Tests

#### Create

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `akh_export_dialog_defaults_to_csv_format`
  - Test type: unit
  - Setup:
    - Construct a new `AkhExportDialog`.
  - Action:
    - Inspect the selected format and the active config panel.
  - Expect:
    - CSV is selected first.
    - The CSV config panel is visible by default.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - None; this is the initial shell contract test.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `akh_export_dialog_swaps_info_and_config_panels_when_format_changes`
  - Test type: unit
  - Setup:
    - Construct a new `AkhExportDialog`.
  - Action:
    - Switch the dialog from CSV to XLSX.
  - Expect:
    - The XLSX config panel becomes active.
    - The info pane content changes to the XLSX description.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The CSV panel remains the default starting state.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `akh_export_dialog_requests_a_resize_after_format_swap`
  - Test type: unit
  - Setup:
    - Construct a new `AkhExportDialog`.
  - Action:
    - Switch between CSV and XLSX formats.
  - Expect:
    - The dialog records a resize request after the active panel changes.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The dialog still opens as a single modal window.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `akh_export_dialog_updates_filename_when_the_active_panel_emits_suffix_changed`
  - Test type: unit
  - Setup:
    - Construct a new `AkhExportDialog`.
  - Action:
    - Emit `.tsv` from the active CSV panel.
    - Swap to the XLSX panel and emit `.xlsx`.
  - Expect:
    - The filename entry updates immediately each time the active panel emits a new suffix.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The shell still performs the same update when the panel is swapped, not only when the filename field is edited directly.

## Implementation Instructions

1. Move the export-window construction logic out of `src/export/dialog.rs` and into the new Blueprint-backed shell.
2. Keep `show_export_options_dialog()` as the app-facing entry point so the rest of the codebase does not need a new export API yet.
3. Use the CSV and XLSX panels created in milestone 1 as the content widgets for the format stack.
4. Keep the info pane and the config pane in sync with the selected format.
5. Resize the shell after each format swap so the window follows the visible content instead of keeping the largest size.
6. Do not add filename-extension rewriting or filesystem validation in this ticket; those belong to milestone 3.

## Acceptance Criteria

- [ ] The export dialog shell is backed by a reusable `AkhExportDialog` wrapper.
- [ ] CSV is the default format when the dialog opens.
- [ ] Selecting XLSX swaps in the XLSX config panel and matching info pane.
- [ ] The shell requests a resize when the active format changes.
- [ ] `show_export_options_dialog()` uses the new shell instead of the old inline layout.

## Out of Scope

- Do not add filename-extension rewriting yet.
- Do not add filesystem validation yet.
- Do not add browse-button behavior yet.
- Do not add overwrite confirmation yet.
- Do not add export execution or export-failure handling yet.
- Do not add PDF support.

# Verification

Run these checks after implementing this ticket:

1. Run the focused shell tests:
   `cargo test akh_export_dialog`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
