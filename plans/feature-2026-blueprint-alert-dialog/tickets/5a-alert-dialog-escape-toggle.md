# Ticket: Add an opt-in Escape toggle to the alert dialog

Depends on: `tickets/4b-error-dialog-escape-keypress-disabled.md`

## Summary

Add an explicit builder flag to `AkhAlertDialog` so callers can choose whether pressing Escape should close the dialog by invoking the cancel path. The alert dialog must default to not installing the Escape handler, and the builder should only enable it when the caller opts in.

This ticket only changes the alert-dialog component itself. It does not update any call sites yet.

## Current Behavior

`src/ui/blueprint/alert_dialog/mod.rs` installs an Escape key controller unconditionally in `AkhAlertDialog::new(...)` or its wrapper path. The dialog has no builder method to disable or enable that behavior, so all instances behave the same way.

## Desired Behavior

`AkhAlertDialog` must expose an opt-in Escape toggle that mirrors the error-dialog pattern, but with a default of disabled.

The dialog must:

- expose a builder method named `with_esc_closable(bool)`
- keep the Escape key controller attached to the dialog window wrapper at all times
- call `handle_escape_keypress()` from the controller only when the pressed key is unmodified `gdk::Key::Escape`
- keep the existing cancel/primary/secondary button behavior unchanged

The dialog window wrapper must always own the keypress listener. The listener must be attached to the dialog window wrapper itself, not to the Blueprint content widget. In the controller's `key-pressed` callback, the code must check that the pressed key is `gdk::Key::Escape` and that the modifier state is empty, then call `handle_escape_keypress()`. The `handle_escape_keypress()` method must be the only place that decides whether Escape is ignored or routed through the cancel path based on `with_esc_closable(...)`.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Add an `esc_closable` state flag to the alert dialog content widget.
  2. Add a builder method named `with_esc_closable(bool)` on `AkhAlertDialog`.
  3. Install the keypress listener on the dialog window wrapper itself.
  4. Make the listener callback call `handle_escape_keypress()` only for unmodified `gdk::Key::Escape`.
  5. Preserve the existing button behavior and button order.

### Types, Classes, and Functions

#### Update

- `AkhAlertDialogContent` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: component
  - Current signature: existing Blueprint-backed content widget
  - New signature: unchanged
  - Required changes:
    1. Store whether Escape closing is enabled.
    2. Expose an internal setter and getter for that state.
    3. Expose any internal helper needed so `handle_escape_keypress()` can decide whether to ignore or cancel.
  - Behavior to preserve:
    - The content still owns the cancel, primary, and secondary buttons.

- `AkhAlertDialog` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: wrapper
  - Current signature: existing dialog wrapper type
  - New signature: unchanged
  - Required changes:
    1. Add `with_esc_closable(bool)` as a fluent builder method.
    2. Install the Escape key controller on the dialog window wrapper.
    3. Leave the rest of the builder API unchanged.
  - Behavior to preserve:
    - The cancel, primary, and secondary callbacks still work the same way.

### Tests

#### Update

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Existing test name: `escape_controller_is_owned_by_the_dialog_wrapper`
  - New test name: `escape_controller_is_owned_by_the_dialog_wrapper_when_enabled`
  - Test type: unit
  - Required changes:
    1. Build one dialog with the default settings and assert that the Escape controller is absent.
    2. Build a second dialog with `with_esc_closable(true)` and assert that the Escape controller is installed on the dialog window wrapper.
    3. In the enabled-path test, call `handle_escape_keypress()` directly.
  - Expect:
    - Escape closing is disabled by default.
    - Escape closing can be explicitly enabled.
    - The enabled-path test verifies the same cancel path through `handle_escape_keypress()`.
  - Existing behavior to preserve:
    - The cancel button remains available even when Escape closing is disabled.

#### Create

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Test name: `escape_closing_is_disabled_by_default`
  - Test type: unit
  - Setup:
    - Construct an alert dialog with the default builder settings.
    - Register an `on_cancel` callback that flips a shared boolean flag.
  - Action:
    - Call `handle_escape_keypress()` directly.
  - Expect:
    - The controller remains attached to the dialog window wrapper.
    - The cancel callback flag remains `false`.
    - The helper reports that Escape is ignored while Escape closing is disabled.
  - Mocks/fixtures:
    - A shared boolean flag.
  - Existing behavior to preserve:
    - The dialog still builds normally and exposes its buttons.

## Implementation Instructions

1. Add a boolean state field to the alert dialog content widget that tracks whether Escape closing is enabled.
2. Add a `with_esc_closable(bool)` builder method on `AkhAlertDialog` and an internal helper on the content widget to set the flag.
3. Install the keypress listener on the dialog window wrapper.
4. Make the listener callback call `handle_escape_keypress()` only for unmodified `gdk::Key::Escape`.
5. Make `handle_escape_keypress()` decide whether Escape is ignored or routed through the cancel path based on `with_esc_closable(...)`.
6. Keep the cancel button and the Escape key using the same cancel path.
7. Update the alert-dialog tests so they assert the default-disabled and explicit-enabled states.

## Acceptance Criteria

- [x] `AkhAlertDialog` keeps the keypress listener attached to the dialog window wrapper.
- [x] `AkhAlertDialog` exposes a `with_esc_closable(bool)` builder method.
- [x] The window listener only forwards unmodified `Escape` to `handle_escape_keypress()`.
- [x] `handle_escape_keypress()` decides whether Escape is ignored or routed through the cancel path based on the builder flag.

## Out of Scope

- Do not update any alert-dialog call sites.
- Do not change the cancel, primary, or secondary button labels.
- Do not change the alert dialog window chrome or layout.
- Do not alter the error dialog or discard dialog.

# Verification

Run these checks after implementing this ticket:

1. Run the alert-dialog unit tests:
   `cargo test ui::blueprint::alert_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
