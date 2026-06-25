# Ticket: Add the export overwrite confirmation prompt

Depends on: `tickets/2a-akh-export-dialog-shell.md`, `tickets/3b-add-export-preflight-validation.md`

## Summary

Add an overwrite confirmation prompt for export targets that already exist. The prompt must use the reusable alert-dialog style so the user sees a clear Cancel path and a non-default destructive Overwrite action before the export proceeds.

This ticket only asks for the overwrite confirmation step. It does not perform the export itself and it does not add export-failure handling yet.

## Current Behavior

The export flow does not ask for confirmation before overwriting an existing export file. If the target file already exists, the later export step would proceed without an explicit user confirmation prompt.

## Desired Behavior

When the selected export target already exists, the export flow must show a confirmation prompt before the file is overwritten.

The prompt must:

- only appear after the folder and filename validations have already passed
- present the full target path to the user
- offer `Cancel` and `Overwrite` actions
- treat `Overwrite` as the non-default destructive action
- keep the export dialog open if the user cancels
- continue the export flow only if the user confirms overwrite

If the target file exists but the export helper later fails with a permission error, the export dialog must not treat that as an overwrite prompt case. The export flow must proceed to the export attempt, receive the error from the export helper, and then show the simplified export-failure error message from ticket `4c`.

Prefer the reusable `AkhAlertDialog` for this prompt. If the existing alert-dialog API cannot style the Overwrite action as destructive without broad churn, extend that wrapper just enough to support a destructive action button.

## Implementation Inventory

### Files to Change

- `src/export/dialog.rs`
  1. Add the overwrite-confirmation branch before the export attempt starts.
  2. Show the prompt when the target file already exists.
  3. Continue the export flow only after the user confirms overwrite.

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Add any minimal button-style support needed to mark `Overwrite` as destructive if the current alert dialog cannot already do that.
  2. Keep the existing close-after-callback behavior intact.

### Types, Classes, and Functions

#### Create

- `show_export_overwrite_prompt` in `src/export/dialog.rs`
  - Kind: function
  - Visibility/export: private
  - Inputs: the parent window, the target path, and the overwrite callback
  - Output/return value: none
  - Behavior:
    - Show a confirmation dialog before overwriting an existing file.
    - Invoke the callback only when the user chooses Overwrite.
    - Only be called after folder and filename validation has already passed.

#### Update

- `AkhAlertDialog` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: class
  - Current signature: already exists from the earlier alert-dialog work
  - New signature: unchanged unless a destructive style hook is needed
  - Required changes:
    1. Support marking the Overwrite action as destructive if the current API cannot already do that.
    2. Keep the callback-before-close behavior unchanged.
    3. Keep Cancel closing the dialog.
  - Behavior to preserve:
    - Existing alert dialog actions still close the window after their callbacks run.

### Tests

#### Create

- Test file: `src/export/dialog.rs`
  - Test name: `export_overwrite_prompt_only_continues_when_overwrite_is_confirmed`
  - Test type: unit
  - Setup:
    - Build the overwrite prompt helper with a sample target path.
  - Action:
    - Trigger Cancel and then Overwrite.
  - Expect:
    - Cancel does not run the overwrite callback.
    - Overwrite runs the overwrite callback exactly once.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The prompt still closes after either action.

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Test name: `alert_dialog_can_style_a_destructive_primary_action`
  - Test type: unit
  - Setup:
    - Construct an `AkhAlertDialog`.
  - Action:
    - Configure the primary action for the overwrite prompt.
  - Expect:
    - The configured button carries the destructive style when requested.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The alert dialog still closes after the button callback runs.

## Implementation Instructions

1. Use the shared alert dialog for the overwrite confirmation if possible.
2. Make Overwrite the dangerous action and keep Cancel as the safe option.
3. Do not start the export until the user has confirmed overwrite.
4. Do not add export-failure handling in this ticket.
5. Keep the dialog open when the user cancels.

## Acceptance Criteria

- [ ] Existing export targets show a confirmation prompt before overwrite.
- [ ] The prompt has `Cancel` and `Overwrite` actions.
- [ ] `Overwrite` is visually the destructive action.
- [ ] Cancel leaves the export flow unchanged.

## Out of Scope

- Do not add export execution yet.
- Do not add export-failure handling yet.
- Do not add PDF support.
- Do not change the filename-extension sync behavior.

# Verification

Run these checks after implementing this ticket:

1. Run the focused overwrite-prompt tests:
   `cargo test export_overwrite_prompt`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
