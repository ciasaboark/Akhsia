# Ticket: Add export preflight validation

Depends on: `tickets/2a-akh-export-dialog-shell.md`, `tickets/3a-sync-format-and-filename-extension.md`

## Summary

Add inline preflight validation to the export dialog shell so the user can see filename and folder problems before they click Export. The dialog must show hidden-by-default error rows under the filename and folder controls, validate those fields when the dialog first appears, and validate again whenever either field changes.

This ticket stops at preflight validation. It does not yet add the folder picker, overwrite confirmation, or the actual export action.

## Current Behavior

The export dialog does not validate the filename or folder while the user is editing them. Errors are only discovered later in the export path, so the shell cannot show inline validation messages or resize to fit them.

## Desired Behavior

The export dialog shell must validate the export target before export and display the first problem inline under the row it belongs to.

Validation is split into two sections and must run in this order:

Output folder validation:

1. Validate that the selected output folder is not null.
2. Validate that the selected output folder exists.
3. Validate that the user can write to the selected output folder.

Output filename validation:

1. Validate that the output filename is valid for the host operating system.
2. Validate that the output filename is not empty.
3. Validate that the output filename is not too long.
4. Check whether the full target path already exists by combining the selected output folder and the output filename.

Validation must stop at the first issue in each section.

The full-path existence warning is only checked when the folder section passes and the filename section passes through the first three checks. The existing-file result is a warning, not an error.

The shell must:

- keep the filename and folder error rows hidden by default
- show an error row only when that row has a validation message
- clear the error row when the field becomes valid again
- recalculate the dialog size whenever an error row appears or disappears
- run validation on first show and on every filename or folder change
- rerun validation when the filename changes because the config panel emits a new suffix
- show folder validation messages below the selected output folder row
- show filename validation messages and the existing-file warning below the selected filename row

Use clear, user-facing error text. Suggested messages:

- `Select an export folder.`
- `The selected export folder does not exist.`
- `You do not have permission to write to the selected export folder.`
- `The output filename is invalid for this operating system.`
- `Enter an output filename.`
- `The output filename is too long.`
- `This file already exists.`

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Add the hidden error rows under the filename and folder controls.
  2. Add validation helpers for the filename and folder fields.
  3. Trigger a resize after validation changes the visible error rows.

- `src/export/dialog.rs`
  1. Call the preflight validation helper when the export dialog first opens.
  2. Re-run preflight validation when the filename or folder changes.
  3. Keep the export callback contract unchanged for now.

### Types, Classes, and Functions

#### Create

- `validate_export_target` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: function
  - Visibility/export: private
  - Inputs: the selected folder path and filename text
  - Output/return value: `ExportTargetValidationOutcome`
  - Behavior:
    - Return the fully resolved export path when the target is valid.
    - Return a user-facing error message when the folder or filename validation fails.
    - Return a warning-style outcome for an existing file after the folder and filename checks pass.

- `ExportTargetValidationOutcome` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: enum
  - Visibility/export: private
  - Variants:
    - `Valid(PathBuf)`
    - `Warning(PathBuf, String)`
    - `Invalid(String)`
  - Behavior:
    - Carry the resolved export path for the valid and warning cases.
    - Carry the warning text only for the existing-file case.
    - Carry the error text for hard validation failures.

- `refresh_export_validation_state` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: function
  - Visibility/export: private
  - Inputs: the current folder, filename, and error labels
  - Output/return value: none
  - Behavior:
    - Show or hide the filename and folder error rows.
    - Request a resize when the visible error rows change.

#### Update

- `AkhExportDialog` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: class
  - Current signature: created in ticket 2a
  - New signature: unchanged
  - Required changes:
    1. Expose a way to read the current filename and folder values.
    2. Expose a way to update the hidden filename and folder error rows.
    3. Expose a way to trigger a resize after the error rows change.
  - Behavior to preserve:
    - The dialog still swaps format panels and rewrites filename suffixes.

### Tests

#### Create

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `export_dialog_validation_rejects_empty_filename`
  - Test type: unit
  - Setup:
    - Construct an `AkhExportDialog` with an empty filename field.
  - Action:
    - Run validation.
  - Expect:
    - Validation returns `Enter a file name.`
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Valid filenames continue to pass.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `export_dialog_validation_rejects_missing_folder`
  - Test type: unit
  - Setup:
    - Construct an `AkhExportDialog` with a folder path that does not exist.
  - Action:
    - Run validation.
  - Expect:
    - Validation returns `The selected export folder does not exist.`
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Existing directories continue to validate successfully.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `export_dialog_validation_rejects_unwritable_target`
  - Test type: unit
  - Setup:
    - Construct an `AkhExportDialog` with a read-only target path.
  - Action:
    - Run validation.
  - Expect:
    - Validation returns a permission error for the selected export folder.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Writable targets continue to validate successfully.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `export_dialog_validation_reports_existing_targets_as_warnings_only_after_folder_and_filename_checks_pass`
  - Test type: unit
  - Setup:
    - Construct an `AkhExportDialog` with a valid folder and a valid filename.
  - Action:
    - Run validation when the target file already exists.
  - Expect:
    - Validation reports `This file already exists.` as a warning.
    - Validation does not report the existing-file warning when the folder is missing or the filename is empty.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Folder and filename hard failures still take precedence over the warning.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `export_dialog_validation_clears_error_rows_after_the_fields_become_valid`
  - Test type: unit
  - Setup:
    - Construct an `AkhExportDialog` with invalid initial values.
  - Action:
    - Correct the filename and folder.
    - Re-run validation.
  - Expect:
    - The error rows are hidden again.
    - The dialog requests another resize after the rows disappear.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Validation still runs on dialog open.

## Implementation Instructions

1. Add the filename and folder error labels to the dialog shell, but keep them hidden by default.
2. Run validation immediately when the dialog is first shown.
3. Re-run validation whenever the filename changes, the selected folder changes, or a config panel emits a new suffix.
4. Use the same resize helper from the shell ticket so the dialog grows and shrinks with the error rows.
5. Keep the validation rules narrow and user-facing. Do not add overwrite handling or export execution in this ticket.

## Acceptance Criteria

- [ ] The export dialog shows inline validation errors for missing or invalid filename and folder values.
- [ ] The error rows start hidden and appear only when needed.
- [ ] The dialog recalculates its size when error rows appear or disappear.
- [ ] Validation runs when the dialog first opens and whenever the filename or folder changes.

## Out of Scope

- Do not add the folder browse button yet.
- Do not add overwrite confirmation yet.
- Do not add export execution yet.
- Do not add export-failure handling yet.
- Do not add PDF support.
- Do not change the export callback contract yet.

# Verification

Run these checks after implementing this ticket:

1. Run the focused validation tests:
   `cargo test export_dialog_validation`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
