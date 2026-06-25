# Ticket: Fix discard-dialog Escape key closing

Depends on: `tickets/3a-discard-dialog-escape-toggle.md`

## Summary

Verify the discard dialog's Escape-to-cancel path actually works when Escape closing is enabled, then fix the controller attachment or event handling if the current listener still fails to close the dialog.

This ticket is only about making the Escape listener behavior correct and testable. It does not change the builder API introduced by the previous ticket.

## Current Behavior

The discard dialog currently has an Escape key controller path in `src/ui/blueprint/discard_dialog/mod.rs`, but there is no test that exercises a real enabled Escape-close path. The dialog was reported as not closing on Escape in the UI, so the listener path needs a focused investigation and a real behavioral test.

## Desired Behavior

When a discard dialog is built with Escape closing enabled, pressing Escape must:

- invoke the cancel callback
- close the dialog window
- keep the discard and save callbacks untouched

If the current controller is attached to the wrong widget or otherwise does not receive the key event, this ticket must correct that attachment so the enabled Escape path works in practice.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/discard_dialog/mod.rs`
  1. Inspect the existing Escape controller installation path and correct it if the listener is attached to the wrong widget or otherwise cannot receive Escape events.
  2. Add or update the helper used by the Escape listener so it actually closes the dialog via the cancel path when Escape is pressed.
  3. Preserve the opt-in Escape toggle added by the previous ticket.

### Types, Classes, and Functions

#### Update

- `AkhDiscardDialog` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: wrapper
  - Current signature: unchanged from the previous ticket
  - New signature: unchanged
  - Required changes:
    1. Ensure the Escape listener fires when Escape closing is enabled.
    2. Ensure the listener invokes the cancel callback and closes the dialog.
  - Behavior to preserve:
    - Escape remains disabled unless enabled by the builder.

- `escape_key_ctl()` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: method
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Continue exposing the installed controller for test assertions.
    2. Reflect the actual attachment path used by the dialog.
  - Behavior to preserve:
    - The method remains test-only and does not change runtime behavior.

### Tests

#### Create

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Test name: `escape_closing_invokes_cancel_callback_when_enabled`
  - Test type: unit
  - Setup:
    - Build a discard dialog with `with_esc_closable(true)` and an `on_cancel` callback that flips a boolean flag.
  - Action:
    - Call `handle_escape_keypress()` directly.
  - Expect:
    - The cancel callback flag becomes `true`.
    - The dialog closes.
    - The dialog's cancel path is exercised through `handle_escape_keypress()`.
  - Mocks/fixtures:
    - A boolean or `Cell<bool>` flag.
  - Existing behavior to preserve:
    - Cancel still runs when the user clicks the cancel button directly.

#### Update

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Existing test name: `escape_closes_via_the_cancel_path`
  - New test name: `escape_closes_via_the_cancel_path_when_enabled`
  - Test type: unit
  - Required changes:
    1. Enable Escape closing explicitly before asserting the cancel path.
    2. Assert the Escape-controller path by calling `handle_escape_keypress()` rather than only the button click path.
  - Expect:
    - The enabled Escape path reaches the cancel callback.
  - Existing behavior to preserve:
    - The cancel callback remains the single exit point for Escape closing.

## Implementation Instructions

1. Reproduce the Escape-key failure using the discard dialog's enabled path.
2. Correct the controller attachment or event propagation so the Escape controller actually reaches the dialog's cancel path.
3. Keep the dialog default-disabled from the previous ticket.
4. Add a real behavioral test that proves Escape closes the dialog only when enabled.

## Acceptance Criteria

- [x] Escape closes the discard dialog when `with_esc_closable(true)` is used.
- [x] Escape invokes the cancel callback rather than a separate code path.
- [x] The new test exercises the real enabled Escape behavior.

## Out of Scope

- Do not change the default Escape-disabled behavior.
- Do not update discard-dialog call sites.
- Do not change button labels or dialog copy.
- Do not alter the error dialog implementation.

# Verification

Run these checks after implementing this ticket:

1. Run the discard-dialog unit tests:
   `cargo test ui::blueprint::discard_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
