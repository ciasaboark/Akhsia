# Ticket: Align reusable dialog Escape handlers with the shared helper

Depends on: `tickets/7d-finalize-escape-listener-forwarding.md`

## Summary

Plain English: the reusable alert, error, and discard dialogs should all use the same Escape flow. The key listener should live on the dialog window wrapper, it should only react to unmodified Escape, and it should call `handle_escape_keypress()`. That helper should be the place where the dialog decides whether Escape is ignored or whether it should trigger the cancel path and close the window.

This ticket updates the three reusable dialogs so their runtime Escape behavior matches that contract exactly, and it updates the tests so they prove the helper is the decision point instead of guessing from controller presence.

## Current Behavior

The reusable alert, error, and discard dialogs still have controller callbacks that make the close/no-close decision inline. In other words, the listener does not consistently hand off to `handle_escape_keypress()`, and the helper is not yet the only place where the enabled/disabled behavior lives.

The existing tests also do not clearly prove that the controller forwards unmodified Escape into `handle_escape_keypress()` while rejecting modified Escape and non-Escape inputs.

## Desired Behavior

After this change:

- `AkhAlertDialog`, `AkhErrorDialog`, and `AkhDiscardDialog` must each keep an `gtk::EventControllerKey` attached to the dialog window wrapper.
- The controller callback must ignore non-Escape keys and modified Escape combinations.
- For unmodified `gdk::Key::Escape`, the controller callback must call `handle_escape_keypress()`.
- `handle_escape_keypress()` must be the only place that decides whether Escape is ignored or whether the dialog routes through the cancel path and closes.
- The unit tests must verify the forwarding rule and the helper behavior without synthesizing a real keyboard event.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Update the Escape controller callback so unmodified Escape calls `handle_escape_keypress()`.
  2. Keep the key controller attached to the dialog window wrapper during construction.
  3. Preserve the current `with_esc_closable(...)` toggle and button dismissal behavior.

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Update the Escape controller callback so unmodified Escape calls `handle_escape_keypress()`.
  2. Keep the key controller attached to the dialog window wrapper during construction.
  3. Preserve the current `with_esc_closable(...)` toggle and close-callback behavior.

- `src/ui/blueprint/discard_dialog/mod.rs`
  1. Update the Escape controller callback so unmodified Escape calls `handle_escape_keypress()`.
  2. Keep the key controller attached to the dialog window wrapper during construction.
  3. Preserve the current `with_esc_closable(...)` toggle and cancel/discard/save behavior.

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Update the Escape-related unit tests so they verify that unmodified Escape is forwarded to `handle_escape_keypress()`.
  2. Keep the existing tests that verify enabled and disabled helper behavior.
  3. Do not synthesize a real GTK key event.

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Update the Escape-related unit tests so they verify that unmodified Escape is forwarded to `handle_escape_keypress()`.
  2. Keep the existing tests that verify enabled and disabled helper behavior.
  3. Do not synthesize a real GTK key event.

- `src/ui/blueprint/discard_dialog/mod.rs`
  1. Update the Escape-related unit tests so they verify that unmodified Escape is forwarded to `handle_escape_keypress()`.
  2. Keep the existing tests that verify enabled and disabled helper behavior.
  3. Do not synthesize a real GTK key event.

### Types, Classes, and Functions

#### Update

- `AkhAlertDialog` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: class
  - Required changes:
    1. Keep the key controller attached to the dialog window wrapper.
    2. Route unmodified Escape into `handle_escape_keypress()` instead of closing inline.
    3. Keep `handle_escape_keypress()` as the gate that decides whether Escape does anything.

- `AkhErrorDialog` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: class
  - Required changes:
    1. Keep the key controller attached to the dialog window wrapper.
    2. Route unmodified Escape into `handle_escape_keypress()` instead of closing inline.
    3. Keep `handle_escape_keypress()` as the gate that decides whether Escape does anything.

- `AkhDiscardDialog` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: class
  - Required changes:
    1. Keep the key controller attached to the dialog window wrapper.
    2. Route unmodified Escape into `handle_escape_keypress()` instead of closing inline.
    3. Keep `handle_escape_keypress()` as the gate that decides whether Escape does anything.

### Tests

#### Update

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Existing test name: `escape_controller_is_installed_and_esc_closable_flag_works`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Add assertions or helper-level checks proving unmodified Escape is the path that reaches `handle_escape_keypress()`.
    2. Keep the existing enabled/disabled helper assertions.
    3. Keep the test free of synthetic GTK keyboard events.
  - Expect:
    - Unmodified Escape reaches `handle_escape_keypress()`.
    - The helper still no-ops when Escape closing is disabled.
  - Existing behavior to preserve:
    - The listener remains attached to the dialog window wrapper.

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Existing test name: `escape_closing_is_enabled_by_default`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Add assertions or helper-level checks proving unmodified Escape is the path that reaches `handle_escape_keypress()`.
    2. Keep the existing enabled/disabled helper assertions.
    3. Keep the test free of synthetic GTK keyboard events.
  - Expect:
    - Unmodified Escape reaches `handle_escape_keypress()`.
    - The helper still no-ops when Escape closing is disabled.
  - Existing behavior to preserve:
    - The listener remains attached to the dialog window wrapper.

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Existing test name: `escape_controller_is_owned_by_the_dialog_wrapper_when_enabled`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Add assertions or helper-level checks proving unmodified Escape is the path that reaches `handle_escape_keypress()`.
    2. Keep the existing enabled/disabled helper assertions.
    3. Keep the test free of synthetic GTK keyboard events.
  - Expect:
    - Unmodified Escape reaches `handle_escape_keypress()`.
    - The helper still no-ops when Escape closing is disabled.
  - Existing behavior to preserve:
    - The listener remains attached to the dialog window wrapper.

## Implementation Instructions

1. Update the three reusable dialog wrappers so their Escape controller callbacks do not decide close behavior inline.
2. Keep the key controller attached to the dialog window wrapper during construction.
3. Make the controller callback forward only unmodified Escape to `handle_escape_keypress()`.
4. Keep `handle_escape_keypress()` as the single gate that decides whether Escape should close the dialog or do nothing.
5. Update the Escape-related unit tests so they verify the forwarding behavior without synthesizing a real GTK key event.
6. Do not change the button dismissal behavior or the visible dialog layouts in this ticket.

## Acceptance Criteria

- [ ] The alert, error, and discard dialogs each keep their key listener attached to the dialog window wrapper.
- [ ] The listener forwards unmodified Escape to `handle_escape_keypress()`.
- [ ] `handle_escape_keypress()` remains the single place that decides whether Escape is ignored or handled.
- [ ] The Escape-related unit tests verify the forwarding rule without synthesizing a GTK key event.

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
