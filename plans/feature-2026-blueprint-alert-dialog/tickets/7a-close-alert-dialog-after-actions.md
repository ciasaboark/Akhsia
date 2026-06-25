# Ticket: Close alert dialogs after action callbacks

Depends on: `tickets/1a-create-reusable-alert-dialog.md`

## Summary

The reusable alert dialog currently invokes the caller-supplied callback for cancel, primary, and secondary buttons, but it does not close the window afterward. That leaves modal dialogs open after the user clicks the action button, which breaks the behavior expected by the converted call sites.

Update the reusable alert dialog so that every action button closes the window after its callback runs. Preserve the existing callback order and keep the callback behavior unchanged apart from the added close step.

## Current Behavior

`AkhAlertDialog` stores action callbacks on the cancel, primary, and secondary buttons, but the button handlers do not close the dialog window after invoking the callback.

As a result, dialogs created by call sites such as `show_missing_connection_warning_dialog(...)` and the page-layout conversion warnings stay open after the user clicks an action button unless the caller closes the window manually.

## Desired Behavior

After this change:

- Clicking any cancel button on `AkhAlertDialog` must invoke the callback and then close the dialog window.
- Clicking any primary button on `AkhAlertDialog` must invoke the callback and then close the dialog window.
- Clicking any secondary button on `AkhAlertDialog` must invoke the callback and then close the dialog window.
- Existing button labels, styles, and callback order must remain unchanged.
- The alert dialog callers should not need to add their own `window.close()` calls just to dismiss the dialog.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Update the reusable alert dialog button wiring so each button callback closes the dialog window after invoking the caller callback.
  2. Preserve the existing callback order: run the caller callback first, then close the window.
  3. Keep the existing button style classes, labels, and button replacement behavior unchanged.

### Types, Classes, and Functions

#### Update

- `AkhAlertDialog` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: class
  - Required changes:
    1. Make the dialog close itself after any action button callback runs.
    2. Preserve the current public builder-style API.
    3. Preserve the current `with_esc_closable(...)` behavior for now; this ticket is only about action-button dismissal.

- `AlertDialogButtonState` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: private helper struct
  - Required changes:
    1. Keep storing the callback and button state.
    2. Ensure the button activation path triggers the caller callback before the dialog closes.
    3. Do not change the button label/style handling.

### Tests

#### Update

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Existing test name: `button_callbacks_fire_once_and_button_roles_are_reassignable`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the test to assert that clicking each configured button still increments the matching callback counter.
    2. Add an assertion that the dialog window is closed after each button click.
    3. Preserve the existing reassignability coverage.
  - Expect:
    - The callback counters still change exactly as before.
    - The dialog window no longer remains open after button activation.
  - Existing behavior to preserve:
    - Button replacement and label reassignment still work.

## Implementation Instructions

1. In `src/ui/blueprint/alert_dialog/mod.rs`, update the reusable button wiring so the dialog window is closed after the callback runs for cancel, primary, and secondary buttons.
2. Keep the callback order unchanged: the callback must run before the window closes.
3. Do not change the alert dialog’s button layout, button labels, or styling.
4. Update the alert-dialog unit test(s) so they assert that the callback fires and the window closes after a button click.
5. Do not modify the converted callers in `src/app.rs` or `src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs` unless a test proves the new reusable dialog still needs an additional fix.

## Acceptance Criteria

- [x] Clicking an alert dialog cancel button invokes its callback and closes the dialog window.
- [x] Clicking an alert dialog primary button invokes its callback and closes the dialog window.
- [x] Clicking an alert dialog secondary button invokes its callback and closes the dialog window.
- [x] The alert dialog unit tests cover the new close-after-click behavior.

## Out of Scope

- Do not change the message body layout.
- Do not change the alert dialog Escape-key behavior in this ticket.
- Do not change the discard dialog or error dialog implementations in this ticket.
- Do not add caller-side `window.close()` calls to the converted app code.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted alert-dialog tests:
   `cargo test ui::blueprint::alert_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
