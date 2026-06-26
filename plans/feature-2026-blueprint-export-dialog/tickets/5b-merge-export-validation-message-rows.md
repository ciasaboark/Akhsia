# Ticket: Merge export validation message rows

Depends on: `None`

## Summary

Update the export dialog validation flow so it uses one shared inline message label instead of separate filename and folder message labels. The dialog should still run the same validation checks as before, but it must evaluate folder and filename validation in one combined pass, stop at the first problem found, and hide the shared label when there is no warning or error to show.

The shared label must render warning styling when the current issue is an overwrite warning and error styling when the current issue is a real validation failure. The validation flow must continue to prioritize error-producing checks before warning-producing checks.

## Current Behavior

The export dialog currently has separate validation message rows in the Blueprint shell, and the validation helpers update them independently. The planned shell layout change collapses those rows into one shared message area, so the implementation needs to route all validation outcomes through a single label while preserving the existing validation order and messages.

## Desired Behavior

The export dialog must:

1. validate the selected folder first
2. validate the filename second
3. only check whether the export target already exists after both folder and filename checks have passed
4. use a single shared validation label below the folder/filename rows
5. hide that label when there is no validation message to show
6. style the label as `error` for hard validation failures
7. style the label as `warning` for overwrite warnings
8. keep stopping at the first issue found

Validation priority must be:

1. folder error
2. filename error
3. overwrite warning

The warning case must remain a warning, not an error. The shared label must display the warning text only when the folder and filename are otherwise valid.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/export_dialog.blp`
  1. Use one shared validation label under the filename/folder section instead of separate filename and folder labels.
  2. Keep the label hidden by default.
  3. Leave the cosmetic spacing and layout updates otherwise intact.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Replace the separate folder and filename validation setters with one helper that updates the shared validation label.
  2. Preserve the existing validation messages and first-failure ordering.
  3. Update the label styling so warnings use the warning class and errors use the error class.

### Types, Classes, and Functions

#### Update

- `AkhExportDialogContent` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: class
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Remove the separate validation label accessors from the shell-facing API if they are no longer needed.
    2. Add a helper that sets the shared label text and applies the severity class.
    3. Keep the filename entry, folder entry, and config panel behavior unchanged.
  - Behavior to preserve:
    - The dialog must still show the same validation text for each failure case.

- `refresh_export_validation_state()` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: method
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Validate the folder first and stop immediately when that check fails.
    2. Validate the filename second and stop immediately when that check fails.
    3. Only run the existing target-exists check after the folder and filename checks pass.
    4. Update the shared validation label with either a warning, an error, or no text.
  - Behavior to preserve:
    - The method must still return the same `ExportTargetValidationOutcome` variants.

#### Remove

- `filename_validation_label` from `src/ui/blueprint/export_dialog/export_dialog.blp`
  - Kind: template child
  - Remove because: the dialog now uses one shared validation label.
  - Behavior that replaces it:
    - The shared validation label displays the message for both folder and filename issues.

- `folder_validation_label` from `src/ui/blueprint/export_dialog/export_dialog.blp`
  - Kind: template child
  - Remove because: the dialog now uses one shared validation label.
  - Behavior that replaces it:
    - The shared validation label displays the message for both folder and filename issues.

### Tests

#### Update

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Existing test name: `export_dialog_validation_rejects_missing_folder`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert the shared validation label becomes visible with the folder error.
    2. Assert the label uses error styling for the folder failure.
    3. Keep the return value and error text unchanged.
  - Expect:
    - Folder validation still fails first and shows an error.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Existing test name: `export_dialog_validation_rejects_empty_filename`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert the shared validation label becomes visible with the filename error.
    2. Assert the label uses error styling for the filename failure.
    3. Keep the return value and error text unchanged.
  - Expect:
    - Filename validation still fails after folder validation has passed.

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Existing test name: `export_dialog_validation_reports_existing_targets_as_warnings_only_after_folder_and_filename_checks_pass`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert the shared validation label becomes visible with the overwrite warning.
    2. Assert the label uses warning styling for the overwrite case.
    3. Keep the warning-only behavior and path return value unchanged.
  - Expect:
    - The overwrite warning is only shown after the folder and filename checks pass.

#### Create

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `export_dialog_validation_hides_the_shared_message_when_inputs_become_valid`
  - Test type: unit
  - Setup:
    - Construct an export dialog with a valid folder and a valid filename.
  - Action:
    - Trigger an invalid folder state, then fix the folder.
    - Trigger an invalid filename state, then fix the filename.
  - Expect:
    - The shared validation label is hidden whenever the inputs are valid.
    - The shared validation label reappears when an error or warning exists.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The validation messages and export-target outcome values remain unchanged.

## Implementation Instructions

1. Replace the two separate validation labels with one shared validation label in the export dialog shell Blueprint.
2. Update the shell validation helper so it validates the folder first, then the filename, then the overwrite warning, stopping at the first issue.
3. Make the shared label switch between error and warning styling based on the current validation severity.
4. Hide the shared label when there is no validation message.
5. Do not change the folder chooser, export submission, or suffix-sync behavior in this ticket.

## Acceptance Criteria

- [ ] The export dialog shows a single shared validation message area below the filename/folder rows.
- [ ] Folder errors appear in the shared message area with error styling.
- [ ] Filename errors appear in the shared message area with error styling.
- [ ] Overwrite warnings appear in the shared message area with warning styling.
- [ ] The shared message area is hidden when there is no validation issue.

## Out of Scope

- Do not change the overwrite prompt dialog.
- Do not change the export submission flow.
- Do not change the config panel swapping behavior.
- Do not change the filename suffix sync behavior.
- Do not add PDF support.

# Verification

Run these checks after implementing this ticket:

1. Run the focused export dialog validation tests:
   `cargo test export_dialog_validation`
   - Expect the command to exit successfully.

2. Run the broader export dialog test module:
   `cargo test export_dialog_`
   - Expect the command to exit successfully.

3. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
