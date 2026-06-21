# Ticket: Add Return-key activation and changed-text gating to AkhRenameItemDialog

Depends on: `tickets/3b-wire-query-rename-dialog.md`

## Summary

Update `AkhRenameItemDialog` so pressing `Return` in the text entry triggers the rename action when the action is available, and so the Rename button is only enabled after the entry text differs from the original value. This keeps the reusable rename dialog aligned with standard rename-edit behavior.

This ticket only changes the reusable rename dialog widget. It does not rewire any query-editor call sites.

## Current Behavior

`AkhRenameItemDialog` pre-fills the entry and exposes rename/cancel callbacks, but it does not yet gate the Rename button on whether the text changed and it does not explicitly treat Return as a rename shortcut.

## Desired Behavior

Extend `AkhRenameItemDialog` with the following behavior:

- The Rename button must be disabled until the entry text differs from the original value passed into the dialog.
- If the entry text matches the original value, the Rename button must remain disabled.
- If the entry text differs from the original value, the Rename button must become enabled.
- Pressing `Return` in the entry must invoke the same rename path as clicking the Rename button, but only when Rename is enabled.
- Pressing `Cancel` must continue to close the dialog without invoking the rename callback.
- The existing entry prefill and select-all behavior must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/rename_item_dialog/mod.rs`
  1. Add dirty-state tracking for the original name value.
  2. Disable and enable the Rename button based on whether the entry text differs from the original value.
  3. Wire Return-key activation to the same rename path as the Rename button when enabled.

- `src/ui/blueprint/rename_item_dialog/rename_item_dialog.blp`
  1. If needed, add any template child or layout hook required to drive the button sensitivity or Return-key behavior.
  2. Preserve the existing layout.

### Types, Classes, and Functions

#### Update

- `AkhRenameItemDialog` in `src/ui/blueprint/rename_item_dialog/mod.rs`
  - Kind: struct
  - Required changes:
    1. Track the original name alongside the current entry contents.
    2. Enable Rename only when the entry differs from the original value.
    3. Invoke the rename callback when Return is pressed and the action is enabled.
  - Behavior to preserve:
    - the dialog still pre-fills the current name
    - the dialog still selects all text on show
    - the dialog still exposes the fluent cancel/rename callbacks

### Tests

#### Update

- Test file: `src/ui/blueprint/rename_item_dialog/mod.rs`
  - Existing test name: `constructs_rename_dialog_with_current_name_and_selects_all_text`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert the Rename button is disabled while the text matches the original name.
    2. Assert the Rename button becomes enabled after the text changes.
    3. Assert Return activates the rename path only when the button is enabled.
  - Expect:
    - the reusable rename dialog behaves like a standard rename editor
  - Existing behavior to preserve:
    - the original name still appears in the entry and is selected on show

## Implementation Instructions

1. Add changed-text gating to the Rename button.
2. Make Return in the entry trigger the rename path when Rename is enabled.
3. Leave the callback/builder API intact.

## Acceptance Criteria

- [x] `AkhRenameItemDialog` disables Rename until the text changes from the original value.
- [x] Pressing `Return` triggers the rename path when Rename is enabled.
- [x] The dialog still pre-fills and selects the original text.

## Out of Scope

- Do not rewire the query editor in this ticket.
- Do not change the cancel behavior in this ticket.
- Do not add duplicate-name validation to the dialog.
- Do not convert any other dialogs in this ticket.

# Verification

Run these checks after implementing this ticket:

1. Run the rename-dialog tests:
   `cargo test ui::blueprint::rename_item_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the shared Blueprint widget tests:
   `cargo test ui::blueprint -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
