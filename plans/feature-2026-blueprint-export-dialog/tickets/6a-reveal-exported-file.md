# Ticket: Reveal the exported file after successful export

Depends on: `tickets/4c-wire-export-submit-and-error-handling.md`

## Summary

Add optional post-export file-manager reveal support to the export dialog flow. When the user clicks `Export` and the export succeeds, the app must reveal the newly created file in the platform file manager only if the `Reveal` checkbox in the export dialog footer is checked.

Use the `showfile` crate for the cross-platform reveal action. On Linux, configure the crate to use `gio` as the backend so the reveal action stays within the gtk-rs stack. Do not reveal the file when export fails, when the export target is invalid, or when the `Reveal` checkbox is unchecked.

## Current Behavior

The export dialog footer already includes a `Reveal` checkbox, but the export flow ignores that state. A successful export closes the dialog without asking the OS to show the file in its parent folder.

## Desired Behavior

After a successful export:

1. Read the state of the `Reveal` checkbox from the export dialog shell.
2. If the checkbox is unchecked, close the export dialog and do nothing else.
3. If the checkbox is checked, ask the OS file manager to reveal the exported file.
4. Only perform the reveal action after the export has completed successfully.
5. Never attempt to reveal the file when export validation fails, when the overwrite prompt is rejected, or when the export operation returns an error.
6. If the reveal action itself fails, keep the export result successful and do not convert that failure into an export error.

The ticket must use the existing exported file path that is already known at export time. The shell must not guess or reconstruct a different path for the reveal step.

## Implementation Inventory

### Files to Change

- `Cargo.toml`
  1. Add the `showfile` crate as a dependency.
  2. Configure the Linux backend to use `gio` as required by the crate.
  3. Keep the dependency limited to the reveal feature; do not add unrelated crates.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Add an accessor for the `Reveal` checkbox so the export flow can read its state.
  2. Add a small helper that invokes the `showfile` reveal API for a concrete exported file path.
  3. Keep the existing export-success close behavior unchanged when the checkbox is not selected.

- `src/export/dialog.rs`
  1. Read the `Reveal` checkbox state when the export action succeeds.
  2. After a successful export, call the reveal helper only when the checkbox is active.
  3. Keep the export dialog open on export failure exactly as it behaves today; the reveal step must never run on failed exports.

- `src/export/dialog.rs` tests
  1. Add a test that verifies a successful export with `Reveal` checked calls the reveal helper for the final exported path.
  2. Add a test that verifies a successful export with `Reveal` unchecked does not call the reveal helper.
  3. Add a test that verifies export failure does not call the reveal helper.

### Types, Classes, and Functions

#### Update

- `AkhExportDialogContent` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: component
  - Current signature: exported Blueprint-backed export dialog content widget
  - New signature: unchanged
  - Required changes:
    1. Expose the `Reveal` checkbox as a template child accessor.
    2. Add a helper that reports whether the checkbox is active.
    3. Preserve the existing footer button and validation behavior unchanged.

- `handle_export_result` in `src/export/dialog.rs`
  - Kind: function
  - Current signature: `fn handle_export_result<W: IsA<gtk::Window>>(dialog: &AkhExportDialog, parent: &W, target_path: &Path, result: Result<(), String>)`
  - New signature: unchanged or extended only if needed to pass reveal state explicitly
  - Required changes:
    1. Trigger the reveal action only after a successful export.
    2. Use the dialog shell’s `Reveal` checkbox state to decide whether to call the reveal helper.
    3. Leave the existing failure path and dialog-closing logic intact.

#### Create

- `reveal_exported_file` in `src/export/dialog.rs` or a small helper module under `src/export/`
  - Kind: function
  - Signature: choose the smallest API that accepts a concrete exported file path and performs the file-manager reveal
  - Visibility/export: private or crate-visible, whichever makes testing easiest
  - Inputs: the final exported file path
  - Output/return value: `Result<(), String>` or equivalent error type that can be logged/ignored by the caller
  - Behavior:
    - Reveal the file in the platform file manager only when requested.
    - Use `showfile` for the cross-platform implementation.
    - On Linux, route through the `gio` backend provided by the crate.
  - Errors/exceptions:
    - Must not crash the app.
    - Must not change the export result from success to failure.
  - Usage:
    - Called only from the successful export path after the `Reveal` checkbox is confirmed active.

### Tests

#### Create

- Test file: `src/export/dialog.rs`
  - Test name: `successful export with Reveal checked calls reveal helper`
  - Test type: unit
  - Setup:
    - Create a dialog shell with a known exported file path.
    - Stub or instrument the reveal helper so the test can detect whether it was called.
  - Action:
    - Simulate a successful export result while the `Reveal` checkbox is active.
  - Expect:
    - The reveal helper is called once with the final exported file path.
    - The export dialog still closes on success.
  - Mocks/fixtures:
    - A stub reveal helper or equivalent test hook.
  - Existing behavior to preserve:
    - The export success path still closes the dialog.

- Test file: `src/export/dialog.rs`
  - Test name: `successful export with Reveal unchecked does not call reveal helper`
  - Test type: unit
  - Setup:
    - Create a dialog shell with a known exported file path.
    - Stub or instrument the reveal helper.
  - Action:
    - Simulate a successful export result while the `Reveal` checkbox is inactive.
  - Expect:
    - The reveal helper is not called.
    - The export dialog still closes on success.
  - Mocks/fixtures:
    - A stub reveal helper or equivalent test hook.
  - Existing behavior to preserve:
    - The export success path still closes the dialog.

- Test file: `src/export/dialog.rs`
  - Test name: `export failure does not call reveal helper`
  - Test type: unit
  - Setup:
    - Create a dialog shell with a known exported file path.
    - Stub or instrument the reveal helper.
  - Action:
    - Simulate a failed export result.
  - Expect:
    - The reveal helper is not called.
    - The export dialog remains open and shows the failure dialog.
  - Mocks/fixtures:
    - A stub reveal helper or equivalent test hook.
  - Existing behavior to preserve:
    - Export failures still show an error dialog.

## Implementation Instructions

1. Add the `showfile` dependency and configure the Linux backend to use `gio` as the crate requires.
2. Expose the `Reveal` checkbox from the Blueprint-backed export dialog content so the export flow can read its state.
3. Add a small reveal helper that accepts the final exported file path and calls the `showfile` API.
4. Update the export success path so the reveal helper runs only after a successful export and only when the checkbox is checked.
5. Leave the existing validation, overwrite, and export-failure flows unchanged except for the optional reveal step after success.
6. Add targeted tests that prove the reveal helper is called only in the successful checked case.

## Acceptance Criteria

- [ ] The export flow reveals the exported file only when the `Reveal` checkbox is checked.
- [ ] The export flow does not reveal the file when the `Reveal` checkbox is unchecked.
- [ ] The export flow does not reveal the file when export fails.
- [ ] The export dialog still closes normally after a successful export.
- [ ] Reveal failures do not convert a successful export into an export error.

## Out of Scope

- Do not change the existing export validation rules.
- Do not change the overwrite prompt behavior.
- Do not change the export file naming rules.
- Do not add any new export formats.
- Do not redesign the footer layout.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted export dialog tests:
   `cargo test export_dialog`
   - Expect the reveal-related tests to pass and the command to exit successfully.

2. Run the full project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
