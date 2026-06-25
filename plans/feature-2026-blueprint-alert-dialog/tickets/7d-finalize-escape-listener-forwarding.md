# Ticket: Finalize the Escape-listener forwarding contract

Depends on: `tickets/7b-normalize-escape-listener-contract.md`

## Summary

Plain English: the dialogs should always own their key listener, and that listener should do one simple job. If the user presses unmodified Escape, the listener should call `handle_escape_keypress()`. That helper should then decide whether Escape is ignored or whether the dialog cancels and closes. The current implementation still mixes those responsibilities.

This ticket makes the alert, error, and discard dialogs follow the same Escape-key contract:
- always attach the listener to the dialog window wrapper,
- only forward unmodified Escape to the helper,
- keep the enabled/disabled decision inside `handle_escape_keypress()`,
- and update the tests so they verify the forwarding rule without synthesizing a real key event.

## Current Behavior

The reusable alert, error, and discard dialogs each install a key controller, but the current controller callback still decides the enabled/disabled behavior inline instead of forwarding unmodified Escape to `handle_escape_keypress()`.

The tests in the three dialog modules also still focus on controller presence and manual helper calls. They do not explicitly prove that the listener forwards only unmodified Escape and rejects modified Escape or non-Escape keys.

## Desired Behavior

After this change:

- `AkhAlertDialog`, `AkhErrorDialog`, and `AkhDiscardDialog` must each install an `gtk::EventControllerKey` on the dialog window wrapper during construction.
- The controller callback must check `gdk::Key::Escape` and must ignore any modifier state before calling `handle_escape_keypress()`.
- The controller callback must ignore non-Escape keys and modified Escape combinations.
- `handle_escape_keypress()` must remain the only place that decides whether Escape is ignored or routed through the cancel path.
- The unit tests must verify the forwarding rule through a helper or equivalent internal method, not by synthesizing a GTK keyboard event.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Make the controller callback call `handle_escape_keypress()` only for unmodified Escape.
  2. Keep the listener attached to the dialog window wrapper unconditionally.
  3. Preserve the current `with_esc_closable(...)` toggle and the existing button behavior.

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Make the controller callback call `handle_escape_keypress()` only for unmodified Escape.
  2. Keep the listener attached to the dialog window wrapper unconditionally.
  3. Preserve the current `with_esc_closable(...)` toggle and close-callback behavior.

- `src/ui/blueprint/discard_dialog/mod.rs`
  1. Make the controller callback call `handle_escape_keypress()` only for unmodified Escape.
  2. Keep the listener attached to the dialog window wrapper unconditionally.
  3. Preserve the current `with_esc_closable(...)` toggle and cancel/save behavior.

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Update the Escape-related unit tests so they verify the listener-to-helper forwarding rule.
  2. Add or update a small internal helper if needed so the tests can check Escape, modified Escape, and non-Escape inputs without synthesizing a GTK event.
  3. Keep the existing button and body tests unchanged except for any required setup changes.

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Update the Escape-related unit tests so they verify the listener-to-helper forwarding rule.
  2. Add or update a small internal helper if needed so the tests can check Escape, modified Escape, and non-Escape inputs without synthesizing a GTK event.
  3. Keep the existing close-callback tests unchanged except for any required setup changes.

- `src/ui/blueprint/discard_dialog/mod.rs`
  1. Update the Escape-related unit tests so they verify the listener-to-helper forwarding rule.
  2. Add or update a small internal helper if needed so the tests can check Escape, modified Escape, and non-Escape inputs without synthesizing a GTK event.
  3. Keep the existing cancel/save/discard tests unchanged except for any required setup changes.

### Types, Classes, and Functions

#### Update

- `AkhAlertDialog` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: class
  - Required changes:
    1. Keep the key controller installed on the dialog window wrapper.
    2. Route only unmodified Escape to `handle_escape_keypress()`.
    3. Keep `handle_escape_keypress()` as the gate that decides whether Escape does anything.

- `AkhErrorDialog` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: class
  - Required changes:
    1. Keep the key controller installed on the dialog window wrapper.
    2. Route only unmodified Escape to `handle_escape_keypress()`.
    3. Keep `handle_escape_keypress()` as the gate that decides whether Escape does anything.

- `AkhDiscardDialog` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: class
  - Required changes:
    1. Keep the key controller installed on the dialog window wrapper.
    2. Route only unmodified Escape to `handle_escape_keypress()`.
    3. Keep `handle_escape_keypress()` as the gate that decides whether Escape does anything.

### Tests

#### Update

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Existing test name: `escape_controller_is_owned_by_the_dialog_wrapper_when_enabled`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that the listener/controller exists even before `with_esc_closable(true)` is called.
    2. Add assertions for unmodified Escape versus modified Escape and non-Escape inputs using a helper or equivalent internal method.
    3. Keep the existing `handle_escape_keypress()` enabled/disabled assertions.
  - Expect:
    - The controller exists regardless of the escape toggle.
    - Only unmodified Escape reaches the helper path.
  - Existing behavior to preserve:
    - `handle_escape_keypress()` still no-ops when Escape closing is disabled.

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Existing test name: `escape_closing_is_enabled_by_default`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that the listener/controller exists even before `with_esc_closable(true)` is called.
    2. Add assertions for unmodified Escape versus modified Escape and non-Escape inputs using a helper or equivalent internal method.
    3. Keep the existing `handle_escape_keypress()` enabled/disabled assertions.
  - Expect:
    - The controller exists regardless of the escape toggle.
    - Only unmodified Escape reaches the helper path.
  - Existing behavior to preserve:
    - `handle_escape_keypress()` still no-ops when Escape closing is disabled.

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Existing test name: `escape_controller_is_owned_by_the_dialog_wrapper_when_enabled`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that the listener/controller exists even before `with_esc_closable(true)` is called.
    2. Add assertions for unmodified Escape versus modified Escape and non-Escape inputs using a helper or equivalent internal method.
    3. Keep the existing `handle_escape_keypress()` enabled/disabled assertions.
  - Expect:
    - The controller exists regardless of the escape toggle.
    - Only unmodified Escape reaches the helper path.
  - Existing behavior to preserve:
    - `handle_escape_keypress()` still no-ops when Escape closing is disabled.

## Implementation Instructions

1. Update the three reusable dialog wrappers so their key controller callbacks always route unmodified Escape through `handle_escape_keypress()`.
2. Keep the controller attached to the dialog window wrapper during construction.
3. Keep `handle_escape_keypress()` as the only place that decides whether Escape closes the dialog or does nothing.
4. Update the unit tests so they verify the forwarding rule for unmodified Escape, modified Escape, and non-Escape inputs without synthesizing a real GTK event.
5. Do not change the dialog layouts or button behavior in this ticket.

## Acceptance Criteria

- [x] The alert, error, and discard dialogs each keep their key listener attached to the dialog window wrapper.
- [x] The key listener forwards only unmodified Escape to `handle_escape_keypress()`.
- [x] `handle_escape_keypress()` remains the only place that decides whether Escape is ignored or handled.
- [x] The Escape-related unit tests verify the forwarding rule without synthesizing a GTK key event.

## Out of Scope

- Do not change the alert-dialog action-button dismissal behavior in this ticket.
- Do not change the visible dialog layouts in this ticket.
- Do not add caller-side Escape handling outside the reusable dialog wrappers.
- Do not convert additional dialogs beyond the alert, error, and discard wrappers listed here.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted dialog tests:
   `cargo test ui::blueprint::alert_dialog -- --nocapture`
   `cargo test ui::blueprint::error_dialog -- --nocapture`
   `cargo test ui::blueprint::discard_dialog -- --nocapture`
   - Expect each command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
