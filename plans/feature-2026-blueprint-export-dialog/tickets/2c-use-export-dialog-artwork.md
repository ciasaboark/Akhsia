# Ticket: Use bundled artwork in the export dialog shell

Depends on: `tickets/2b-correct-export-dialog-layout.md`

## Summary

Replace the export dialog shell’s placeholder format glyphs with the bundled PNG artwork stored under `assets/`. The shell must use the export artwork in two places: the large info card on the left and the smaller format selector icons at the top.

Use the existing bundled files `assets/document_csv.png` and `assets/document_xlsx.png`. The shell must load them with `include_bytes!`, turn them into GTK textures, and apply them to the existing `GtkImage` widgets. The info card must display the larger artwork at 96px, and the top format selector buttons must display the smaller artwork at 32px.

## Current Behavior

The export dialog shell still uses symbolic placeholder icons in the info card and format selector buttons. The shell does not yet load or display the bundled PNG artwork from `assets/`.

## Desired Behavior

The export dialog shell must display the bundled export artwork instead of symbolic placeholder icons.

Required behavior:

- load `assets/document_csv.png` and `assets/document_xlsx.png` with `include_bytes!`
- convert each PNG into a `gtk::gdk::Texture`
- use the CSV artwork in the CSV info card and the CSV format selector button
- use the XLSX artwork in the XLSX info card and the XLSX format selector button
- display the info card artwork at `96px`
- display the top selector artwork at `32px`
- keep the info card and selector images synchronized with the active export format
- preserve the existing shell layout from ticket `2b`

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/export_dialog.blp`
  1. Add template child IDs for the top selector icon images so the shell can set their paintables from Rust.
  2. Keep the info card image as a template child and make sure its pixel size stays at `96px`.
  3. Remove the placeholder symbolic icon names from the export artwork images so the shell can provide the PNG paintables instead.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Add `include_bytes!` constants for `assets/document_csv.png` and `assets/document_xlsx.png`.
  2. Load those bytes into `gtk::gdk::Texture` values and apply them to the info card image and the top selector images.
  3. Update the format-info helper so switching between CSV and XLSX also swaps the displayed artwork.

- `plans/feature-2026-blueprint-export-dialog/README.md`
  1. Add this ticket to Milestone 2 after `tickets/2b-correct-export-dialog-layout.md`.
  2. Keep the checklist order aligned with the implementation order.

### Types, Classes, and Functions

#### Update

- `AkhExportDialogContent` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: class
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Add template children for the CSV and XLSX selector images if needed.
    2. Provide accessors for the top selector images so the shell can assign paintables.
    3. Keep the existing info card image accessor in place.

- `AkhExportDialog::new` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Load the CSV and XLSX textures once when the dialog shell is created.
    2. Assign the textures to the selector icons before the dialog is shown.
    3. Initialize the info card artwork to match the default CSV selection.

- `AkhExportDialogContent::set_format_info` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Continue updating the title and description text.
    2. Update the info card image paintable to match the selected format.
    3. Preserve the existing resize behavior and format-switch behavior unchanged.

### Tests

#### Update

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Existing test name: `akh_export_dialog_defaults_to_csv_format`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that the CSV selector icon and the info card image both have paintables.
    2. Assert that the selector artwork uses the 32px size and the info artwork uses the 96px size.
  - Expect:
    - The CSV artwork is visible in the default state.
  - Existing behavior to preserve:
    - CSV remains selected by default.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Existing test name: `akh_export_dialog_swaps_info_and_config_panels_when_format_changes`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that switching to XLSX updates the info card artwork as well as the text.
    2. Keep the config-panel swap assertions intact.
  - Expect:
    - The XLSX artwork replaces the CSV artwork when the selected format changes.
  - Existing behavior to preserve:
    - The active config panel still swaps correctly.

## Implementation Instructions

1. Update the export dialog shell template so the top selector images have template IDs and fixed 32px sizing.
2. Add `include_bytes!` constants for `assets/document_csv.png` and `assets/document_xlsx.png` in the export dialog shell module.
3. Add a helper that converts each PNG byte slice into a `gtk::gdk::Texture`.
4. Set the CSV and XLSX selector button icons once during dialog construction.
5. Update the info card helper to swap the info icon paintable whenever the selected format changes.
6. Keep the current layout behavior, resize behavior, and format-selection behavior unchanged.
7. Update the export-dialog unit tests so they verify both the loaded artwork and the expected pixel sizes.

## Acceptance Criteria

- [ ] The CSV selector button uses the bundled CSV PNG artwork at 32px.
- [ ] The XLSX selector button uses the bundled XLSX PNG artwork at 32px.
- [ ] The left info card uses the bundled artwork for the active format at 96px.
- [ ] Switching formats updates the info card artwork without changing the rest of the shell layout.
- [ ] The export-dialog unit tests cover the artwork loading and size behavior.

## Out of Scope

- Do not change the CSV or XLSX config panel widgets.
- Do not add PDF export artwork or PDF export UI.
- Do not change the filename suffix logic.
- Do not change the export validation logic.
- Do not change the dialog layout beyond the image widget wiring required for this ticket.

# Verification

Run these checks after implementing this ticket:

1. Run the focused export-dialog tests:
   `cargo test akh_export_dialog`
   - Expect the command to pass.

2. Run the project build:
   `cargo build`
   - Expect the command to pass.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
