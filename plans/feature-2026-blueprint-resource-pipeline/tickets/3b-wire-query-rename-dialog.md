# Ticket: Wire the query editor to AkhRenameItemDialog

Depends on: `tickets/3a-create-akh-rename-item-dialog.md`

## Summary

Update the query-tab rename flow in `src/ui/report_editor/query_tab.rs` so it uses the reusable `AkhRenameItemDialog` created by the previous ticket. This ticket should keep the existing query-specific duplicate-name validation in the query editor layer, but move the dialog shell itself to the new Blueprint-backed widget.

## Current Behavior

`show_rename_query_dialog(...)` in `src/ui/report_editor/query_tab.rs` still builds a bespoke GTK window manually, including its entry field and footer buttons.

The query editor also performs duplicate-name validation after the user submits a renamed query. That validation should remain in the query editor layer, not inside the generic dialog widget.

## Desired Behavior

Refactor the query rename flow so it opens `AkhRenameItemDialog` instead of building its own window.

Required behavior:

- The dialog title must remain `Rename Query`.
- The dialog must prefill the entry with the current query name.
- The dialog must select all text in the entry when shown.
- Clicking `Cancel` must close the dialog without renaming anything.
- Clicking `Rename` or pressing `Enter` in the entry must hand the new name back to the query editor.
- The query editor must continue to perform duplicate-name validation after the dialog returns a new name.
- If validation fails, the existing query error dialog path should still show the validation error to the user.

Do not move duplicate-name validation into the dialog widget itself.

## Implementation Inventory

### Files to Change

- `src/ui/report_editor/query_tab.rs`
  1. Replace the manual rename dialog window with `AkhRenameItemDialog`.
  2. Keep the current query-name prefill and select-all behavior.
  3. Preserve the existing duplicate-name validation and query refresh behavior in the query-tab layer.

- `src/ui/blueprint/mod.rs`
  1. If needed, export any rename-dialog module symbols required by the query-tab wiring.

### Types, Classes, and Functions

#### Update

- `show_rename_query_dialog` in `src/ui/report_editor/query_tab.rs`
  - Kind: function
  - Current signature: `fn show_rename_query_dialog<F>(parent: &gtk::Window, current_name: &str, on_accept: F) where F: Fn(String) + 'static`
  - New signature: unchanged unless the new dialog wrapper requires a small compile-time adjustment
  - Required changes:
    1. Construct and present `AkhRenameItemDialog` instead of building a standalone GTK window.
    2. Pass the current query name into the dialog and keep the text selected when shown.
    3. Keep duplicate-name validation and error reporting in the existing query-tab logic after the dialog returns the new name.
  - Behavior to preserve:
    - the query editor still blocks duplicate query names
    - the query list still refreshes after a successful rename
    - the existing error dialog is still shown when validation fails

### Tests

#### Update

- Test file: `src/ui/report_editor/query_tab.rs`
  - Existing test name: `show_rename_query_dialog_...` if a direct unit test exists for the helper, otherwise locate the existing rename-dialog test by searching for the helper name.
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert the rename flow now uses `AkhRenameItemDialog`.
    2. Assert the current query name is still prefilled and selected.
    3. Assert duplicate-name validation remains in the query-tab layer.
  - Expect:
    - the query rename flow uses the new reusable Blueprint-backed dialog shell
  - Existing behavior to preserve:
    - duplicate query names are still rejected with the existing error message

## Implementation Instructions

1. Replace the hand-built query rename window in `show_rename_query_dialog(...)` with `AkhRenameItemDialog`.
2. Keep the query-tab duplicate-name validation logic where it already lives.
3. Use the dialog callback to hand the renamed text back to the query editor.
4. Preserve the current success path that updates the query list and refreshes the submit state.

## Acceptance Criteria

- [ ] `show_rename_query_dialog(...)` uses `AkhRenameItemDialog` instead of building its own GTK window.
- [ ] The query editor still pre-fills and selects the current query name.
- [ ] Duplicate-name validation still happens in the query-tab layer and still shows the existing validation error.
- [ ] Successful renames still update the query list and refresh the submit controls.

## Out of Scope

- Do not add duplicate-name validation to `AkhRenameItemDialog`.
- Do not change any other query editor behavior.
- Do not convert any other dialogs in this ticket.
- Do not change the manage-connections or app-level dialogs.

# Verification

Run these checks after implementing this ticket:

1. Run the query-tab tests:
   `cargo test ui::report_editor::query_tab -- --nocapture`
   - Expect the command to exit successfully.

2. Run the Blueprint widget tests:
   `cargo test ui::blueprint -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
