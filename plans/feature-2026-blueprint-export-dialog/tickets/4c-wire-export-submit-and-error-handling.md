# Ticket: Wire export submission and error handling

Depends on: `tickets/3b-add-export-preflight-validation.md`, `tickets/4a-implement-export-folder-browse.md`, `tickets/4b-add-export-overwrite-prompt.md`

## Summary

Make the Export button perform the export and keep the export dialog open when the export fails. The shell must send the selected path and request to the app, wait for the export result, close the export dialog only after success, and show an `AkhErrorDialog` when the export fails.

This ticket also makes the app-side export helper return a `Result` instead of showing the error dialog directly so the export shell can decide whether to close or stay open. The shell uses a standard `std::sync::mpsc` result sender and a GTK idle callback to observe the result on the main thread.

## Current Behavior

The current app export path still relies on the older one-shot accept flow. The export action closes the dialog path too early for the new shell design, and the export error is handled immediately in `src/app.rs` instead of being reported back to the shell so the shell can remain open on failure.

## Desired Behavior

Clicking Export must:

- build the final export path from the selected folder and filename
- send the export request to the app
- wait for the app’s export result
- keep the overwrite prompt path separate from the export-error path
- close the export dialog only when the export succeeds
- keep the export dialog open when the export fails
- show an `AkhErrorDialog` with a simplified export failure message when the export fails
- remember the last successful export folder only after the export succeeds

The simplified export failure message must name the full target path and state that the file cannot be saved because the user does not have sufficient permission.

The required user-facing shape is:

- `File <path> cannot be saved. You do not have sufficient permission to write to the selected location.`

The overwrite confirmation prompt and the export error message are separate flows:

1. If the target file already exists, show the overwrite prompt.
2. If the user confirms overwrite, attempt the export.
3. If the export attempt fails, show the simplified export failure message.
4. Keep the export dialog open when the export attempt fails.

The app-side export helper must return `Result<(), String>` so the shell can react to success or failure. The shell must receive that result on the main thread, not from a blocking call. Use a standard `std::sync::mpsc::Sender<Result<(), String>>` for the result handoff and poll the receiver from the GTK main loop.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Change `AppInput::ExportReport` to carry a result sender for the export outcome.
  2. Change `export_active_report()` to return `Result<(), String>` instead of showing the error dialog directly.
  3. Send the export result back to the shell after the export attempt finishes.

- `src/export/dialog.rs`
  1. Send the export request to the app together with a result channel.
  2. Close the export dialog only after the result channel reports success.
  3. Show `AkhErrorDialog` when the result channel reports an error.
  4. Render the simplified permission message from the error string and the full target path.

### Types, Classes, and Functions

#### Create

- `export_result_channel` setup in `src/export/dialog.rs`
  - Kind: helper setup
  - Visibility/export: private
  - Inputs: none
  - Output/return value: a standard `std::sync::mpsc` sender/receiver pair for `Result<(), String>`
  - Behavior:
    - Deliver the export result back to the shell on the main thread using a GTK idle callback that polls the receiver.
    - Keep the overwrite-confirmation flow separate from the final export result flow.

#### Update

- `AppInput::ExportReport` in `src/app.rs`
  - Kind: enum variant
  - Current signature: `ExportReport { path: PathBuf, request: ExportRequest }`
  - New signature: `ExportReport { path: PathBuf, request: ExportRequest, result_sender: std::sync::mpsc::Sender<Result<(), String>> }`
  - Required changes:
    1. Carry the export result sender so the shell can observe success or failure.
    2. Preserve the existing `path` and `request` fields.
    3. Keep the message name unchanged.

- `export_active_report()` in `src/app.rs`
  - Kind: function
  - Current signature: returns `()`
  - New signature: returns `Result<(), String>`
  - Required changes:
    1. Stop showing `AkhErrorDialog` directly from this helper.
    2. Return the export failure instead.
    3. Preserve the success path that remembers the last export folder.
  - Behavior to preserve:
    - CSV and XLSX exports still use the same underlying writer functions.

- `show_error_dialog()` in `src/app.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. No changes required for this ticket.
    2. Keep it available for other app flows.
  - Behavior to preserve:
    - Other app-level error paths keep using the shared error dialog helper.

### Tests

#### Create

- Test file: `src/export/dialog.rs`
  - Test name: `export_dialog_closes_only_after_a_successful_export_result`
  - Test type: unit
  - Setup:
    - Construct the export dialog shell with a fake result sender.
  - Action:
    - Send an `Ok(())` result through the channel.
  - Expect:
    - The export dialog closes.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Failed exports keep the dialog open.

- Test file: `src/export/dialog.rs`
  - Test name: `export_dialog_shows_error_dialog_and_stays_open_on_export_failure`
  - Test type: unit
  - Setup:
    - Construct the export dialog shell with a fake result sender.
  - Action:
    - Send an `Err(String)` result through the channel.
  - Expect:
    - `AkhErrorDialog` is shown with the simplified export failure message.
    - The export dialog remains open.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Success still closes the export dialog.

- Test file: `src/app.rs`
  - Test name: `export_active_report_returns_the_export_error_instead_of_showing_a_dialog`
  - Test type: unit
  - Setup:
    - Call `export_active_report()` with an export path that cannot be written.
  - Action:
    - Capture the return value.
  - Expect:
    - The function returns the export error.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Successful exports still update the last export folder setting.

- Test file: `src/export/dialog.rs`
  - Test name: `export_dialog_formats_permission_failures_as_simplified_path_messages`
  - Test type: unit
  - Setup:
    - Construct the export dialog shell with a target path and an export error string.
  - Action:
    - Deliver a permission error through the export result channel.
  - Expect:
    - The dialog shows the simplified message `File <path> cannot be saved. You do not have sufficient permission to write to the selected location.`
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Non-permission export errors still render through the shared error dialog path.

## Implementation Instructions

1. Add a result channel between the shell and the app so the shell can tell whether export succeeded.
2. Change the app-side export helper to return a `Result` and stop showing the error dialog directly.
3. Close the export dialog only after the result channel reports success.
4. Show `AkhErrorDialog` from the shell when the result channel reports failure.
5. Preserve the existing success path that remembers the last export folder.
6. Render a simplified permission-error message that names the full target path when export fails.
7. Do not change the filename-extension or validation helpers in this ticket.

## Acceptance Criteria

- [ ] The Export button actually runs the export.
- [ ] Export success closes the export dialog.
- [ ] Export failure shows `AkhErrorDialog`.
- [ ] Export failure leaves the export dialog open.
- [ ] The last export folder is remembered only after a successful export.

## Out of Scope

- Do not add PDF support.
- Do not change the browse-button behavior.
- Do not change the overwrite prompt behavior.
- Do not change the filename-extension sync behavior.
- Do not change the preflight validation behavior.

# Verification

Run these checks after implementing this ticket:

1. Run the focused export-flow tests:
   `cargo test export_dialog_`
   - Expect the command to exit successfully.

2. Run the app tests for the export helper:
   `cargo test export_active_report`
   - Expect the command to exit successfully.

3. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
