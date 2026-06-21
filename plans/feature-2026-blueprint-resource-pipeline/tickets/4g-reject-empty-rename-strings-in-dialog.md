# Ticket: Reject empty rename strings inside the rename dialog

Depends on: `tickets/3a-create-akh-rename-item-dialog.md`, `tickets/3b-wire-query-rename-dialog.md`

## Summary

Move blank-name rejection back into the reusable rename dialog so the query rename flow no longer has to trim and silently drop empty values in the callback. The dialog should treat an empty entry as invalid input and keep Rename disabled until the entry contains a non-empty value that differs from the original name.

This ticket only changes the reusable rename dialog widget and the query-tab call site. It does not add new rename flows.

## Current Behavior

`show_rename_query_dialog(...)` in `src/ui/report_editor/query_tab.rs` trims the dialog result and silently ignores blank names inside the callback. The dialog widget itself only compares the current entry text to the original name, so an entry that is blank but different from the original still looks eligible until the callback rejects it.

## Desired Behavior

Make the reusable rename dialog responsible for rejecting blank strings before they reach the callback.

Required behavior:

- The Rename button must remain disabled when the entry text is blank.
- The Rename button must remain disabled when the entry text matches the original value.
- The Rename button must only become enabled when the entry text is both non-empty and different from the original value.
- The query rename callback should no longer need to trim and drop blank values as a safety net.
- The dialog's current prefill and select-all behavior must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/rename_item_dialog/mod.rs`
  1. Update the rename-button sensitivity logic so blank text is treated as invalid input.
  2. Keep the button disabled when the entry text is blank or unchanged.
  3. Add or update tests that exercise the blank-name case directly in the dialog widget.

- `src/ui/report_editor/query_tab.rs`
  1. Remove the callback-side `trim().is_empty()` guard from `show_rename_query_dialog(...)`.
  2. Keep the dialog title, subtitle, and description unchanged.
  3. Continue forwarding valid rename results to `on_accept`.

### Types, Classes, and Functions

#### Update

- `AkhRenameItemDialogContent::update_rename_button_sensitivity` in `src/ui/blueprint/rename_item_dialog/mod.rs`
  - Kind: function
  - Required changes:
    1. Treat blank entry text as invalid.
    2. Disable Rename when the entry is blank or unchanged.
    3. Keep the existing prefill/select-all flow unchanged.

- `show_rename_query_dialog` in `src/ui/report_editor/query_tab.rs`
  - Kind: function
  - Required changes:
    1. Remove the duplicate blank-name trim guard from the callback.
    2. Leave the dialog shell and prompt copy unchanged.
    3. Rely on the rename dialog's own validation to prevent empty names from being accepted.

### Tests

#### Update

- Test file: `src/ui/blueprint/rename_item_dialog/mod.rs`
  - Existing test module: `#[cfg(test)] mod tests`
  - Existing test name: `rename_button_disabled_when_text_matches_original`
  - New behavior to assert:
    - rename remains disabled when the entry is blank as well as when it matches the original

- Test file: `src/ui/blueprint/rename_item_dialog/mod.rs`
  - Existing test module: `#[cfg(test)] mod tests`
  - New test name: `rename_button_stays_disabled_for_blank_entry_text`
  - Test type: unit
  - Setup:
    - construct `AkhRenameItemDialog` with a non-empty original name
  - Action:
    - set the entry text to an empty string or whitespace-only string
  - Expect:
    - the Rename button remains insensitive

- Test file: `src/ui/blueprint/rename_item_dialog/mod.rs`
  - Existing test module: `#[cfg(test)] mod tests`
  - New test name: `rename_callback_is_not_invoked_for_blank_entry_text`
  - Test type: unit
  - Setup:
    - construct `AkhRenameItemDialog` with a callback that records whether it ran
  - Action:
    - set the entry text to blank and emit the rename button click
  - Expect:
    - the callback is not invoked

## Implementation Instructions

1. Move blank-name rejection into `AkhRenameItemDialog`.
2. Remove the duplicate blank-name guard from `show_rename_query_dialog(...)`.
3. Keep the rename dialog's existing prefill and select-all behavior unchanged.
4. Add tests that prove blank entries keep Rename disabled and do not invoke the callback.
5. Commit the changes after the ticket verifies successfully.

## Acceptance Criteria

- [ ] The Rename button stays disabled for blank or whitespace-only names.
- [ ] The Rename button stays disabled when the text matches the original name.
- [ ] The query-tab rename callback no longer has to discard blank names.
- [ ] The dialog still pre-fills the original name and selects it on show.

## Out of Scope

- Do not change the discard dialog in this ticket.
- Do not change the error dialog in this ticket.
- Do not add a new rename flow in this ticket.
- Do not change the rename dialog title or description copy.

# Verification

Run these checks after implementing this ticket:

1. Run the rename-dialog tests:
   `cargo test ui::blueprint::rename_item_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the query-tab tests:
   `cargo test ui::report_editor::query_tab -- --nocapture`
   - Expect the command to exit successfully.

3. Run the shared Blueprint widget tests:
   `cargo test ui::blueprint -- --nocapture`
   - Expect the command to exit successfully.

4. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
