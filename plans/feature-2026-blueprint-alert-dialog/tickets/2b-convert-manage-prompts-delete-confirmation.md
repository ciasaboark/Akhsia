# Ticket: Convert the manage-prompts delete confirmation to the discard dialog

Depends on: None

## Summary

Replace the inline GTK prompt-delete confirmation window with the reusable `AkhDiscardDialog`. The report prompt deletion flow should keep the same warning text and the same destructive final action, but the dialog shell and footer should come from the shared discard component.

This ticket only covers the prompt deletion confirmation shown from the prompt manager.

## Current Behavior

`show_delete_prompt_confirmation_dialog(...)` in `src/ui/manage_prompts.rs` still constructs a custom `gtk::Window` with a label warning, a `Cancel` button, and a `Delete` button styled inline with `destructive-action`.

## Desired Behavior

`show_delete_prompt_confirmation_dialog(...)` must use `AkhDiscardDialog` instead of a custom `gtk::Window`.

The dialog must:

- keep the title `Delete Prompt`
- show the message `Delete prompt "{prompt_name}"?`
- show the description `This removes the prompt definition from the current report.`
- use `Cancel` as the cancel label
- use `Delete` as the discard label
- keep the save button hidden
- invoke the existing `on_confirm` callback when the discard action is chosen
- close on cancel and discard
- remain modal relative to the supplied parent window

## Implementation Inventory

### Files to Change

- `src/ui/manage_prompts.rs`
  1. Replace the custom `gtk::Window` construction in `show_delete_prompt_confirmation_dialog(...)` with `AkhDiscardDialog`.
  2. Keep the current warning copy and delete callback behavior unchanged.
  3. Remove any now-unused inline footer/button construction code from the helper.

### Types, Classes, and Functions

#### Update

- `show_delete_prompt_confirmation_dialog(...)` in `src/ui/manage_prompts.rs`
  - Kind: function
  - Current signature: `fn show_delete_prompt_confirmation_dialog(parent: &gtk::Window, prompt_name: &str, on_confirm: impl Fn() + 'static)`
  - New signature: unchanged
  - Required changes:
    1. Replace the custom GTK window body with `AkhDiscardDialog`.
    2. Set the dialog title, message, description, and labels to match the existing prompt-delete copy.
    3. Wire the discard callback to the existing `on_confirm` closure.
  - Behavior to preserve:
    - The dialog remains modal relative to the prompt manager window.
    - Cancel still closes without deleting the prompt.
    - Delete still removes the prompt only after confirmation.

### Tests

#### Create

- Test file: `src/ui/manage_prompts.rs`
  - Test name: `build_delete_prompt_confirmation_dialog_uses_akh_discard_dialog`
  - Test type: unit
  - Setup:
    - Build the prompt-delete dialog for a sample prompt name.
  - Action:
    - Inspect the returned `AkhDiscardDialog`.
  - Expect:
    - The title is `Delete Prompt`.
    - The message matches `Delete prompt "..."?`.
    - The description matches the current prompt-delete warning.
    - The cancel label is `Cancel`.
    - The discard label is `Delete`.
    - The save button stays hidden.
  - Mocks/fixtures:
    - A sample prompt name string.
  - Existing behavior to preserve:
    - The discard callback still triggers the caller-supplied deletion logic.

## Implementation Instructions

1. Replace the inline window creation in `show_delete_prompt_confirmation_dialog(...)` with `AkhDiscardDialog`.
2. Use `with_title`, `with_message`, `with_description`, `with_cancel_label`, `with_discard_label`, and discard callback wiring to preserve the existing behavior.
3. Keep this dialog simple; do not add extra controls or custom body widgets.
4. Add a focused unit test that verifies the discard dialog configuration.

## Acceptance Criteria

- [x] The prompt-delete dialog uses `AkhDiscardDialog`.
- [x] The warning copy and destructive action text stay the same.
- [x] The save button remains hidden.
- [x] The unit test verifies the discard dialog configuration.

## Out of Scope

- Do not change the prompt list layout.
- Do not change prompt deletion behavior beyond the dialog shell.
- Do not alter prompt validation or add new prompt input controls.
- Do not modify any other dialogs in the prompt manager.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted prompt-manager test slice:
   `cargo test manage_prompts::tests -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
