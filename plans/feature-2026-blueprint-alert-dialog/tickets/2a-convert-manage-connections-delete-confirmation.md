# Ticket: Convert the manage-connections delete confirmation to the discard dialog

Depends on: None

## Summary

Replace the inline GTK delete-confirmation window in the manage-connections flow with the reusable `AkhDiscardDialog` component. This keeps destructive connection removal aligned with the existing discard-style dialog behavior instead of maintaining a one-off window layout.

The manage-connections dialog should keep the same confirmation copy, the same destructive action, and the same modal/parent behavior. Only the dialog implementation should change.

## Current Behavior

`show_delete_confirmation_dialog(...)` in `src/ui/manage_connections.rs` still builds a custom `gtk::Window` with a vertical box, a warning label, and a bottom row of `Cancel` and `Delete` buttons. The delete button is styled with `destructive-action` inline and the window is created manually instead of using the reusable discard dialog.

## Desired Behavior

`show_delete_confirmation_dialog(...)` must construct and present `AkhDiscardDialog` instead of building a custom window.

The dialog must:

- keep the title `Delete Connection`
- show the message `Delete connection "{connection_name}"?`
- show the description `This removes the saved connection definition from Akhsia.`
- use `Cancel` as the cancel label
- use `Delete` as the discard label
- keep the save button hidden
- invoke the existing `on_confirm` callback when the discard action is chosen
- close the dialog when either cancel or discard is clicked
- remain modal and transient for the supplied parent window

## Implementation Inventory

### Files to Change

- `src/ui/manage_connections.rs`
  1. Replace the custom `gtk::Window` construction in `show_delete_confirmation_dialog(...)` with `AkhDiscardDialog`.
  2. Preserve the existing delete callback and parent-window wiring when switching to the reusable dialog.
  3. Remove any now-unused inline footer/button construction code from the helper.

### Types, Classes, and Functions

#### Update

- `show_delete_confirmation_dialog(...)` in `src/ui/manage_connections.rs`
  - Kind: function
  - Current signature: `fn show_delete_confirmation_dialog(parent: &gtk::Window, connection_name: &str, on_confirm: impl Fn() + 'static)`
  - New signature: unchanged
  - Required changes:
    1. Replace the custom GTK window body with `AkhDiscardDialog::new(...)`.
    2. Set the dialog title, message, description, and labels to match the current copy.
    3. Wire the discard callback to the existing `on_confirm` closure.
  - Behavior to preserve:
    - The dialog remains modal relative to the caller.
    - The dialog still closes when cancel is chosen.
    - The dialog still performs the delete action only after the user confirms.

### Tests

#### Create

- Test file: `src/ui/manage_connections.rs`
  - Test name: `build_delete_confirmation_dialog_uses_akh_discard_dialog`
  - Test type: unit
  - Setup:
    - Build the delete-confirmation dialog for a sample connection name.
  - Action:
    - Inspect the returned `AkhDiscardDialog`.
  - Expect:
    - The window title is `Delete Connection`.
    - The message text matches `Delete connection "..."?`.
    - The description text matches the current delete warning.
    - The cancel label is `Cancel`.
    - The discard label is `Delete`.
    - The save button stays hidden.
  - Mocks/fixtures:
    - A sample connection name string.
  - Existing behavior to preserve:
    - The helper still supports the existing delete callback path when the discard button is activated.

## Implementation Instructions

1. Replace the inline window creation in `show_delete_confirmation_dialog(...)` with `AkhDiscardDialog`.
2. Use `with_title`, `with_message`, `with_description`, `with_cancel_label`, `with_discard_label`, and the discard callback wiring to preserve the current user-facing text and delete behavior.
3. Do not add extra controls or body widgets; this confirmation should remain a simple discard-style dialog.
4. Add a focused unit test that inspects the resulting discard dialog configuration.

## Acceptance Criteria

- [x] The manage-connections delete dialog uses `AkhDiscardDialog`.
- [x] The dialog preserves the current warning copy and destructive delete action.
- [x] The save button remains hidden.
- [x] The unit test verifies the discard dialog configuration.

## Out of Scope

- Do not convert the import-rename dialog yet.
- Do not change the connection import file chooser.
- Do not change the delete logic itself or the list refresh behavior.
- Do not redesign the warning text.
- Do not add any new dialog roles or body widgets.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted manage-connections test slice:
   `cargo test manage_connections::tests -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
