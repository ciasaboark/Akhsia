# Ticket: Persist export dialog settings across runs

Depends on: `tickets/6e-store-export-panel-key-values.md`

## Summary

Add persisted export-dialog settings to the application preferences so the export flow remembers the last selected format, the last reveal checkbox state, the last export folder, and the most recently used panel key/value data across application runs.

The export dialog must read these saved values when it opens, apply safe fallbacks when the saved export folder no longer exists, and keep an in-memory draft while the dialog is open. Changes made in the dialog should update the draft immediately, but the preferences file should only be written when the user clicks `Export`.

## Current Behavior

The export dialog currently starts from hard-coded or session-only defaults. It does not persist the last selected export format, the reveal checkbox state, or the last export-specific panel settings in the application preferences file.

## Desired Behavior

When the export dialog opens:

1. Read the last-used export dialog settings from `AppSettings`.
2. If a saved export folder exists on disk, use it as the initial folder.
3. If the saved folder does not exist, fall back to the user’s Documents folder.
4. If the user’s Documents folder is unavailable, fall back to the user’s home folder.
5. Restore the last selected export format if it is valid.
6. Restore the last reveal checkbox state.
7. Load the active panel’s saved key/value settings into that panel.

While the dialog is open:

1. Keep an in-memory draft of the export dialog settings.
2. Update the draft whenever the user changes the export format, reveal checkbox, folder, or panel controls.
3. Do not write the preferences file yet.

When the user clicks `Export`:

1. Write the current draft settings back to the application preferences.
2. Then continue with the existing validation, overwrite, and export pipeline.

This ticket does not require the dialog shell to understand the internal shape of CSV/XLSX panel options. It only needs to store and restore whatever panel key/value state the active panel provides.

## Implementation Inventory

### Files to Change

- `src/app_settings.rs`
  1. Add export-dialog settings storage for the last selected export format, the last reveal checkbox state, the last export folder, and the active panel key/value stores.
  2. Ensure the new fields serialize and deserialize with defaults so older preference files continue to load.
  3. Keep the existing settings tree and persistence behavior intact.

- `src/app.rs`
  1. Load export-dialog settings into application state when the app starts.
  2. Persist the export-dialog settings back through `PreferenceStore` when `Export` is clicked.
  3. Preserve the existing folder-history behavior for other dialogs.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Add helpers for loading export-dialog state into the shell when the dialog opens.
  2. Add helpers for updating the in-memory draft when the user changes the folder, format, reveal checkbox, or panel state.
  3. Keep the shell ignorant of panel-specific option shapes.

- `src/export/dialog.rs`
  1. Read the persisted export-dialog settings when opening the export dialog.
  2. Write the current draft settings back before export work begins.
  3. Keep the existing validation, overwrite, reveal, and spinner flows unchanged except for the settings persistence step.

### Types, Classes, and Functions

#### Update

- `AppSettings` in `src/app_settings.rs`
  - Kind: struct
  - Current signature: persisted application preferences tree with `reports`, `view`, `desktop_integration`, `files`, and `connection_profiles`
  - New signature: add export-dialog settings fields
  - Required changes:
    1. Add export-dialog preference storage.
    2. Keep serde defaulting compatible with previous settings files.
    3. Preserve all existing settings fields.

- `PreferenceStore` in `src/app_settings.rs`
  - Kind: struct
  - Current signature: typed settings store that loads and persists the preferences tree
  - New signature: unchanged or extended only as needed to store export-dialog settings
  - Required changes:
    1. Persist the new export-dialog settings fields.
    2. Keep the existing `set` and `settings` behavior intact.
    3. Do not change unrelated preference keys.

#### Create

- `ExportDialogSettings` in `src/app_settings.rs`
  - Kind: struct
  - Signature: container for persisted export-dialog state
  - Visibility/export: crate-visible
  - Inputs: selected export format, reveal checkbox state, last export folder, and panel key/value data
  - Output/return value: one persisted export-dialog state object
  - Behavior:
    - Stores the last used values for the export dialog.
    - Provides defaults when fields are missing.
  - Errors/exceptions:
    - Must not throw.
  - Usage:
    - Stored under `AppSettings`.

### Tests

#### Update

- Test file: `src/app_settings.rs`
  - Existing test name: locate the app settings serialization tests
  - New test name: unchanged or expanded with export-dialog settings coverage
  - Test type: unit
  - Required changes:
    1. Add a round-trip test that persists and reloads the export-dialog settings.
    2. Add a test that missing export-dialog fields fall back to defaults.
    3. Add a test that the saved export folder is read only when it still exists.
  - Expect:
    - The new settings fields serialize and deserialize without breaking older settings data.

- Test file: `src/export/dialog.rs`
  - Existing test name: locate the export dialog open-state tests
  - New test name: unchanged or expanded with export-dialog settings restore coverage
  - Test type: unit
  - Required changes:
    1. Add coverage that the last format is restored when valid.
    2. Add coverage that the last reveal checkbox state is restored.
    3. Add coverage that the saved export folder falls back when missing.
  - Expect:
    - The dialog opens with the persisted settings when available.

## Implementation Instructions

1. Add a persisted export-dialog settings object to the application settings tree.
2. Restore those settings when the export dialog opens.
3. Update only the in-memory draft while the dialog is open.
4. Write the draft back to preferences only when the user clicks `Export`.
5. Use the saved folder only if it still exists, then fall back to Documents, then Home.
6. Do not move panel schema knowledge into the shell.

## Acceptance Criteria

- [x] The export dialog restores the last used format.
- [x] The export dialog restores the last reveal checkbox state.
- [x] The export dialog restores the last export folder when it still exists.
- [x] The export dialog falls back to Documents, then Home, when the saved folder does not exist.
- [x] The preferences file is updated when `Export` is clicked, not on every intermediate control change.

## Out of Scope

- Do not change export validation rules.
- Do not change overwrite, reveal, or spinner behavior.
- Do not redesign the dialog layout.
- Do not add new export formats.
- Do not require the shell to understand CSV or XLSX field names.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted app settings and export dialog tests:
   `cargo test app_settings`
   - Expect the settings persistence tests to pass and the command to exit successfully.

2. Run the export dialog tests:
   `cargo test export_dialog`
   - Expect the dialog restore tests to pass and the command to exit successfully.

3. Run the full project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
