# Ticket: Add Escape-close behavior and close callbacks to AkhErrorDialog

Depends on: `tickets/2d-convert-manage-connections-error-dialog.md`

## Summary

Update `AkhErrorDialog` so it can optionally close on `Escape` and notify callers when the window closes. This makes the reusable error dialog self-contained for keyboard dismissal and lets later callers observe close events when they need to.

This ticket only changes the reusable error dialog widget. It does not rewire any call sites.

## Current Behavior

`AkhErrorDialog` closes when the action button is clicked, but it does not yet expose a configurable `Escape`-to-close behavior or a close callback hook.

## Desired Behavior

Extend `AkhErrorDialog` with the following behavior:

- The dialog must expose a `set_esc_closable(bool)` or equivalent builder-style configuration method.
- When Escape-closing is enabled, pressing `Escape` must close the dialog.
- When Escape-closing is disabled, pressing `Escape` must not close the dialog.
- The dialog must expose a close callback hook that runs when the dialog is closed.
- The close callback must run for every close path, including button close and Escape close when enabled.
- The existing action-button close behavior must remain unchanged.
- The Escape behavior must be factored into a small internal helper so the unit tests can call it directly instead of synthesizing a keyboard event.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Add configurable Escape-to-close behavior to `AkhErrorDialog`.
  2. Add a close callback hook that runs when the dialog closes.
  3. Factor the Escape decision into a small internal helper that the unit tests can call directly.
  4. Preserve the existing title, button label, icon, and message behavior.

- `src/ui/blueprint/error_dialog/error_dialog.blp`
  1. If needed, add any template child or signal wiring required for Escape handling or close callbacks.
  2. Preserve the existing dialog layout.

### Types, Classes, and Functions

#### Update

- `AkhErrorDialog` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: GTK subclass / dialog window wrapper
  - Required changes:
    1. Add a fluent or setter-style API to enable or disable Escape closing.
    2. Add a close callback hook that runs when the window closes.
    3. Factor the Escape handling into a helper method that the unit tests can call directly.
    4. Keep the existing action-button close behavior unchanged.
  - Behavior to preserve:
    - the default title remains `Error`
    - the default button label remains `OK`
    - the dialog still supports plain-text and markup messages

### Tests

#### Update

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Existing test name: `constructs_with_default_title_button_and_plain_message` or similar, if present
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Call the internal Escape-handling helper directly when Escape-closing is enabled and assert that it closes the dialog.
    2. Call the same helper directly when Escape-closing is disabled and assert that it does not close the dialog.
    3. Assert the close callback runs when the dialog closes through the helper-driven Escape path and through the button path.
  - Expect:
    - the reusable error dialog handles keyboard dismissal and close notification correctly
  - Existing behavior to preserve:
    - the action button still closes the dialog

## Implementation Instructions

1. Add configurable Escape-to-close behavior to the reusable error dialog.
2. Add a close callback hook that runs for every close path.
3. Factor the Escape handling into a helper that unit tests can call directly.
4. Keep the rest of the dialog behavior unchanged.

## Acceptance Criteria

- [x] `AkhErrorDialog` can be configured to close on Escape or ignore Escape.
- [x] `AkhErrorDialog` exposes a close callback that runs whenever the dialog closes.
- [x] The action button still closes the dialog as before.

## Out of Scope

- Do not rewire any call sites in this ticket.
- Do not change the rename dialog in this ticket.
- Do not convert any other dialogs in this ticket.
- Do not change the dialog layout unless required for close handling.

# Verification

Run these checks after implementing this ticket:

1. Run the error-dialog tests:
   `cargo test ui::blueprint::error_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the shared Blueprint widget tests:
   `cargo test ui::blueprint -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
