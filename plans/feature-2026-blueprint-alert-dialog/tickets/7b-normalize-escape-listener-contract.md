# Ticket: Normalize the Escape-listener contract across reusable dialogs

Depends on: `tickets/1a-create-reusable-alert-dialog.md`, `tickets/2a-convert-manage-connections-delete-confirmation.md`, `tickets/3a-discard-dialog-escape-toggle.md`, `tickets/4a-error-dialog-escape-keypress-enabled.md`, `tickets/5a-alert-dialog-escape-toggle.md`

## Summary

The reusable alert, error, and discard dialogs do not yet follow the final Escape-key contract consistently. The dialog wrapper should always own the key listener, the listener should only forward unmodified Escape, and `handle_escape_keypress()` should be the single place that decides whether Escape is ignored or routed through the cancel path when Escape-to-close is enabled.

Update the reusable alert, error, and discard dialog wrappers so the key listener is always installed on the dialog window wrapper and the listener explicitly forwards only unmodified `gdk::Key::Escape` to `handle_escape_keypress()`. Update the unit tests so they verify the forwarding rule without synthesizing a real GTK key event.

## Current Behavior

The three reusable dialogs currently diverge from the final contract in different ways:

- The key controller is only installed when Escape closing is enabled.
- The controller callback in each dialog handles Escape directly instead of consistently routing through `handle_escape_keypress()`.
- The current tests mostly assert whether the controller exists or call `handle_escape_keypress()` directly, but they do not explicitly verify the listener forwarding rule for unmodified Escape versus other keys or modifier combinations.

## Desired Behavior

After this change:

- `AkhAlertDialog`, `AkhErrorDialog`, and `AkhDiscardDialog` must each install an `gtk::EventControllerKey` on the dialog window wrapper during construction.
- The controller callback must check for `gdk::Key::Escape` with no modifiers before forwarding to `handle_escape_keypress()`.
- The controller callback must ignore modified Escape presses and all non-Escape keys.
- `handle_escape_keypress()` must be the place where the `esc_closable` flag decides whether Escape is ignored or whether the dialog is cancelled and then closed.
- The unit tests must verify the listener-forwarding rule by calling an internal helper directly, not by synthesizing a real keyboard event.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Install the key controller on the dialog window wrapper unconditionally.
  2. Move the Escape/no-modifier filtering into the controller callback or a small internal helper that the controller callback calls.
  3. Keep `handle_escape_keypress()` as the gate that decides whether Escape actually closes the dialog.

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Install the key controller on the dialog window wrapper unconditionally.
  2. Forward only unmodified Escape to `handle_escape_keypress()`.
  3. Keep the `esc_closable` decision inside `handle_escape_keypress()`.

- `src/ui/blueprint/discard_dialog/mod.rs`
  1. Install the key controller on the dialog window wrapper unconditionally.
  2. Forward only unmodified Escape to `handle_escape_keypress()`.
  3. Keep the `esc_closable` decision inside `handle_escape_keypress()`.

### Types, Classes, and Functions

#### Update

- `AkhAlertDialog` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: class
  - Required changes:
    1. Always own the `gtk::EventControllerKey` listener on the dialog window wrapper.
    2. Filter the listener callback so only unmodified Escape is forwarded.
    3. Keep `handle_escape_keypress()` as the branch that decides whether Escape does anything.

- `AkhErrorDialog` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: class
  - Required changes:
    1. Always own the `gtk::EventControllerKey` listener on the dialog window wrapper.
    2. Filter the listener callback so only unmodified Escape is forwarded.
    3. Keep `handle_escape_keypress()` as the branch that decides whether Escape does anything.

- `AkhDiscardDialog` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: class
  - Required changes:
    1. Always own the `gtk::EventControllerKey` listener on the dialog window wrapper.
    2. Filter the listener callback so only unmodified Escape is forwarded.
    3. Keep `handle_escape_keypress()` as the branch that decides whether Escape does anything.

### Tests

#### Update

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Existing test name: `escape_closing_is_enabled_by_default`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the assertions so the dialog always exposes the listener/controller, regardless of `with_esc_closable(...)`.
    2. Add assertions for the key-filter helper or equivalent internal helper so unmodified Escape is accepted and modified Escape or non-Escape keys are rejected.
    3. Keep the helper-level `handle_escape_keypress()` enabled/disabled assertions.
  - Expect:
    - The listener exists even when escape closing is disabled.
    - The helper only forwards unmodified Escape.
  - Existing behavior to preserve:
    - `handle_escape_keypress()` still no-ops when Escape closing is disabled.

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Existing test name: `escape_closing_is_enabled_by_default`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the assertions so the dialog always exposes the listener/controller, regardless of `with_esc_closable(...)`.
    2. Add assertions for the key-filter helper or equivalent internal helper so unmodified Escape is accepted and modified Escape or non-Escape keys are rejected.
    3. Keep the helper-level `handle_escape_keypress()` enabled/disabled assertions.
  - Expect:
    - The listener exists even when escape closing is disabled.
    - The helper only forwards unmodified Escape.
  - Existing behavior to preserve:
    - `handle_escape_keypress()` still no-ops when Escape closing is disabled.

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Existing test name: `escape_closing_is_enabled_by_default`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the assertions so the dialog always exposes the listener/controller, regardless of `with_esc_closable(...)`.
    2. Add assertions for the key-filter helper or equivalent internal helper so unmodified Escape is accepted and modified Escape or non-Escape keys are rejected.
    3. Keep the helper-level `handle_escape_keypress()` enabled/disabled assertions.
  - Expect:
    - The listener exists even when escape closing is disabled.
    - The helper only forwards unmodified Escape.
  - Existing behavior to preserve:
    - `handle_escape_keypress()` still no-ops when Escape closing is disabled.

## Implementation Instructions

1. In each reusable dialog wrapper, install the `gtk::EventControllerKey` on the dialog window wrapper unconditionally.
2. In the controller callback, forward only `gdk::Key::Escape` with no modifiers to `handle_escape_keypress()`.
3. Make `handle_escape_keypress()` the single place where the `esc_closable` flag determines whether the dialog should close or do nothing.
4. Add or update a small internal helper if needed so the tests can verify the listener-forwarding rule by calling the helper directly.
5. Update the unit tests in the three dialog modules so they verify:
   - the listener exists even when Escape closing is disabled,
   - unmodified Escape is accepted,
   - modified Escape and non-Escape keys are rejected,
   - `handle_escape_keypress()` still no-ops when Escape closing is disabled.
6. Do not synthesize real GTK keypress events in the tests.

## Acceptance Criteria

- [ ] The alert, error, and discard dialogs each install their Escape listener on the dialog window wrapper unconditionally.
- [ ] The listener forwards only unmodified Escape to `handle_escape_keypress()`.
- [ ] `handle_escape_keypress()` remains the branch that decides whether Escape is ignored or routed through the cancel path.
- [ ] The Escape-related unit tests verify the forwarding rule without synthesizing a GTK key event.

## Out of Scope

- Do not change the alert-dialog button dismissal behavior in this ticket.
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
