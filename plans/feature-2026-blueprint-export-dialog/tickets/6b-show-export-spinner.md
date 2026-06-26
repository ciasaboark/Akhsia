# Ticket: Show a busy spinner while the export is running

Depends on: `tickets/4c-wire-export-submit-and-error-handling.md`

## Summary

Add an in-button busy indicator to the export dialog so users can tell that a long-running export is still in progress. When the user clicks `Export`, disable both `Export` and `Cancel`, start a `Gtk.Spinner` that appears to the right of the `Export` label, and keep the spinner visible until the export operation completes.

If the export fails, stop the spinner and re-enable both buttons so the user can correct the problem or try again. If the export succeeds, the dialog closes and no additional cleanup is required.

## Current Behavior

The export dialog currently shows a plain suggested-action `Export` button and a plain `Cancel` button. When export work is running, the UI does not provide a dedicated busy indicator, and the buttons remain interactive until the export result arrives.

## Desired Behavior

When the user clicks `Export`:

1. Disable both the `Export` and `Cancel` buttons immediately.
2. Replace the export button’s simple text-only child with a child that contains the label and a `Gtk.Spinner` to its right, or otherwise ensure the spinner appears to the right of the text inside the same button.
3. Start the spinner animation before the export work is handed off.
4. Keep the spinner visible and running until the export result is received.
5. If the export succeeds, close the dialog without restoring the controls because the dialog is going away.
6. If the export fails, stop the spinner, hide it, and re-enable both buttons so the user can retry or cancel.

The export button must continue to behave like the primary action button while idle. The spinner must not appear during normal dialog display, and it must not remain visible after a failed export once the UI has been restored.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/export_dialog.blp`
  1. Replace the export button’s plain label with a child container that can hold both the `Export` label and a `Gtk.Spinner`.
  2. Keep the spinner hidden or inactive by default.
  3. Preserve the existing footer layout and suggested-action styling.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Add template children or accessors for the export button spinner and the export/cancel enable state if needed.
  2. Add helpers to start and stop the spinner and to disable/re-enable the footer buttons during export.
  3. Keep the existing export dialog validation and resize behavior unchanged.

- `src/export/dialog.rs`
  1. Set the export dialog into a busy state immediately after the user clicks `Export` and the export is accepted for processing.
  2. Restore the buttons and stop the spinner only when the export fails.
  3. Leave the success path unchanged except for the dialog closing as it already does.

- `src/export/dialog.rs` tests
  1. Add a test that verifies the spinner is started and the footer buttons are disabled when export begins.
  2. Add a test that verifies the spinner is stopped and the footer buttons are re-enabled when export fails.
  3. Add a test that verifies the success path still closes the dialog without requiring manual cleanup.

### Types, Classes, and Functions

#### Update

- `AkhExportDialogContent` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: component
  - Current signature: exported Blueprint-backed export dialog content widget
  - New signature: unchanged
  - Required changes:
    1. Expose the spinner widget that lives inside the export button.
    2. Expose helpers or accessors for toggling the export/cancel button sensitivity.
    3. Preserve all existing footer behavior when the dialog is idle.

- `handle_export_result` in `src/export/dialog.rs`
  - Kind: function
  - Current signature: `fn handle_export_result<W: IsA<gtk::Window>>(dialog: &AkhExportDialog, parent: &W, target_path: &Path, result: Result<(), String>)`
  - New signature: unchanged or extended only if needed to restore button state on failure
  - Required changes:
    1. Restore the buttons and stop the spinner on `Err(...)`.
    2. Keep the success path closing the dialog immediately.
    3. Do not show the spinner again during success cleanup.

#### Create

- `set_export_busy_state` in `src/ui/blueprint/export_dialog/mod.rs` or `src/export/dialog.rs`
  - Kind: function
  - Signature: choose the smallest API that can enable/disable the footer buttons and start/stop the spinner
  - Visibility/export: private or crate-visible, whichever makes testing easiest
  - Inputs: a busy boolean or equivalent start/stop request
  - Output/return value: none
  - Behavior:
    - When busy, disable `Export` and `Cancel` and start the spinner.
    - When not busy, stop the spinner and re-enable the buttons.
  - Errors/exceptions:
    - Must not panic in normal export flows.
  - Usage:
    - Called when export begins and when a failure result arrives.

### Tests

#### Create

- Test file: `src/export/dialog.rs`
  - Test name: `export click disables footer buttons and starts spinner`
  - Test type: unit
  - Setup:
    - Create the export dialog shell and stub or inspect the spinner/button state.
  - Action:
    - Simulate clicking `Export` and entering the busy state.
  - Expect:
    - The spinner is visible or spinning.
    - `Export` and `Cancel` are disabled.
  - Mocks/fixtures:
    - Spinner state hook or direct widget state assertions.
  - Existing behavior to preserve:
    - The export action still proceeds into the existing export pipeline.

- Test file: `src/export/dialog.rs`
  - Test name: `failed export restores footer buttons and stops spinner`
  - Test type: unit
  - Setup:
    - Create the export dialog shell in the busy state.
  - Action:
    - Deliver a failed export result.
  - Expect:
    - The spinner is stopped or hidden.
    - `Export` and `Cancel` are re-enabled.
  - Mocks/fixtures:
    - Spinner state hook or direct widget state assertions.
  - Existing behavior to preserve:
    - Export failures still show the error dialog and keep the export dialog open.

- Test file: `src/export/dialog.rs`
  - Test name: `successful export closes dialog without restoring footer controls`
  - Test type: unit
  - Setup:
    - Create the export dialog shell in the busy state.
  - Action:
    - Deliver a successful export result.
  - Expect:
    - The dialog closes.
    - No extra manual restoration is required.
  - Mocks/fixtures:
    - Spinner state hook or direct widget state assertions.
  - Existing behavior to preserve:
    - Successful exports still close the dialog.

## Implementation Instructions

1. Add a `Gtk.Spinner` into the export button’s Blueprint child so it can appear to the right of the `Export` text.
2. Add helper methods that switch the footer between idle and busy states.
3. Disable both footer buttons while the export is running.
4. Start the spinner as soon as export work begins.
5. Stop the spinner and re-enable the buttons only when export fails.
6. Leave the success path unchanged except for the existing close-on-success behavior.

## Acceptance Criteria

- [ ] Clicking `Export` disables the `Export` and `Cancel` buttons immediately.
- [ ] The export button shows a spinner to the right of the text while export work is running.
- [ ] Failed exports stop the spinner and re-enable the footer buttons.
- [ ] Successful exports still close the dialog without extra cleanup.

## Out of Scope

- Do not change export validation rules.
- Do not change the reveal checkbox behavior.
- Do not change the overwrite prompt behavior.
- Do not change how the final export file path is built.
- Do not redesign the rest of the footer layout.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted export dialog tests:
   `cargo test export_dialog`
   - Expect the spinner-related tests to pass and the command to exit successfully.

2. Run the full project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
