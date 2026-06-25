# Ticket: Implement the export folder browse button

Depends on: `tickets/2a-akh-export-dialog-shell.md`, `tickets/3b-add-export-preflight-validation.md`

## Summary

Wire the export dialog’s Browse button so it opens a folder-only chooser and updates the export dialog’s selected folder when the user picks a new directory. The chooser must select folders, not files, because the export dialog keeps the filename in a separate text field.

This ticket only handles folder selection and the resulting state update. It does not yet add overwrite confirmation or the actual export action.

## Current Behavior

The export dialog shell has a folder row, but the Browse button is not yet wired to a folder chooser. The selected folder state cannot be changed from the UI.

## Desired Behavior

Clicking Browse must open a modal folder chooser configured for directory selection only.

The browse flow must:

- open with the current selected folder if one is already present
- fall back to the shell’s initial export directory when no folder is selected yet
- allow the user to choose a folder, not a full file path
- update the dialog’s folder row immediately after the user confirms a folder
- re-run the preflight validation from ticket `3b` after the folder changes
- keep the export dialog open after a folder is chosen
- use the folder path as GTK returns it and leave any path normalization to the validation helper

The browse helper must be reusable so later tickets can verify the chooser configuration directly.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Add the folder-chooser helper used by the Browse button.
  2. Update the selected folder field when the user confirms a folder.
  3. Re-run validation after the folder changes.

- `src/export/dialog.rs`
  1. Wire the shell’s Browse button to the new folder-chooser helper.
  2. Keep the rest of the export flow unchanged for now.

### Types, Classes, and Functions

#### Create

- `build_export_folder_chooser_dialog` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: function
  - Visibility/export: private
  - Inputs: the transient parent window and an optional initial folder path
  - Output/return value: a configured `gtk::FileChooserDialog`
  - Behavior:
    - Use folder selection mode.
    - Preselect the initial folder when one is available.
    - Add `Cancel` and `Select` buttons.

- `apply_export_folder_selection` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: function
  - Visibility/export: private
  - Inputs: the selected folder and the export dialog shell
  - Output/return value: none
  - Behavior:
    - Update the shell’s folder row.
    - Trigger validation after the folder changes.
    - Leave path normalization to the later validation and export helpers.

#### Update

- `AkhExportDialog` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: class
  - Current signature: created in ticket 2a
  - New signature: unchanged
  - Required changes:
    1. Expose a way to read and update the selected folder path.
    2. Expose a way to run validation after the folder selection changes.
    3. Expose the Browse button for the shell wiring if a test needs it.
  - Behavior to preserve:
    - The dialog still swaps format panels and rewrites filename suffixes.

### Tests

#### Create

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `export_folder_chooser_dialog_uses_select_folder_action`
  - Test type: unit
  - Setup:
    - Call the folder-chooser helper with a sample parent window.
  - Action:
    - Inspect the chooser action and button labels.
  - Expect:
    - The chooser uses folder-selection mode.
    - The chooser exposes `Cancel` and `Select` buttons.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Initial folder preselection still works when a valid folder is provided.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `export_folder_selection_updates_the_shell_and_revalidates`
  - Test type: unit
  - Setup:
    - Construct an `AkhExportDialog` with a known folder.
  - Action:
    - Apply a different folder selection.
  - Expect:
    - The dialog updates the selected folder field.
    - Validation runs again after the update.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The dialog remains open after the folder change.

## Implementation Instructions

1. Use a folder-only GTK chooser, not a file-save chooser, because the filename stays in the export dialog.
2. Reuse the selected-folder state already owned by the export dialog shell.
3. Update the folder row immediately after the user confirms a folder.
4. Re-run the validation helper from ticket 3b after the folder changes.
5. Do not add overwrite handling or the actual export action in this ticket.

## Acceptance Criteria

- [ ] The Browse button opens a folder-only chooser.
- [ ] The chooser preselects the current folder when possible.
- [ ] Choosing a new folder updates the export dialog’s folder row.
- [ ] Folder changes re-run preflight validation.

## Out of Scope

- Do not add overwrite confirmation yet.
- Do not add export execution yet.
- Do not add export-failure handling yet.
- Do not add PDF support.
- Do not change the export callback contract yet.

# Verification

Run these checks after implementing this ticket:

1. Run the focused browse-flow tests:
   `cargo test export_folder_chooser_dialog`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
