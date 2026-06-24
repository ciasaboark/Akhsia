# Ticket: Add an opt-in Escape toggle to the discard dialog

Depends on: None

## Summary

Add an explicit builder flag to `AkhDiscardDialog` so callers can choose whether pressing Escape should close the dialog by invoking the cancel path. The discard dialog must default to not installing the Escape handler, and the builder should only enable it when the caller opts in.

This ticket only changes the discard-dialog component itself. It does not update any call sites yet.

## Current Behavior

`src/ui/blueprint/discard_dialog/mod.rs` installs an Escape key controller unconditionally in `AkhDiscardDialog::new(...)`. The dialog has no builder method to disable or enable that behavior, so all instances behave the same way.

## Desired Behavior

`AkhDiscardDialog` must expose an opt-in Escape toggle that mirrors the error-dialog pattern, but with a default of disabled.

The dialog must:

- default to not installing an Escape key controller
- expose a builder method named `with_esc_closable(bool)`
- install the Escape controller only when Escape closing is enabled
- return `None` from the Escape-controller accessor when Escape closing is disabled
- keep the existing cancel/discard/save button behavior unchanged

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/discard_dialog/mod.rs`
  1. Add an `esc_closable` state flag to the discard dialog content widget.
  2. Add a builder method named `with_esc_closable(bool)` on `AkhDiscardDialog`.
  3. Change the dialog constructor so it only installs the Escape controller when the flag is enabled.
  4. Preserve the existing cancel callback path and the existing default button configuration.

### Types, Classes, and Functions

#### Update

- `AkhDiscardDialogContent` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: component
  - Current signature: existing Blueprint-backed content widget
  - New signature: unchanged
  - Required changes:
    1. Store whether Escape closing is enabled.
    2. Expose an internal setter and getter for that state.
  - Behavior to preserve:
    - The content still owns the cancel, discard, and save buttons.

- `AkhDiscardDialog` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: wrapper
  - Current signature: existing dialog wrapper type
  - New signature: unchanged
  - Required changes:
    1. Add `with_esc_closable(bool)` as a fluent builder method.
    2. Only install the Escape key controller when Escape closing is enabled.
    3. Leave the rest of the builder API unchanged.
  - Behavior to preserve:
    - The cancel, discard, and save callbacks still work the same way.

### Tests

#### Update

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Existing test name: `escape_controller_is_owned_by_the_dialog_wrapper`
  - New test name: `escape_controller_is_owned_by_the_dialog_wrapper_when_enabled`
  - Test type: unit
  - Required changes:
    1. Build one dialog with the default settings and assert that the Escape controller is absent.
    2. Build a second dialog with `with_esc_closable(true)` and assert that the Escape controller is installed.
  - Expect:
    - Escape closing is disabled by default.
    - Escape closing can be explicitly enabled.
  - Existing behavior to preserve:
    - The cancel button remains available even when Escape closing is disabled.

#### Create

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Test name: `escape_closing_is_disabled_by_default`
  - Test type: unit
  - Setup:
    - Construct a discard dialog with the default builder settings.
    - Register an `on_cancel` callback that flips a shared boolean flag.
  - Action:
    - Simulate an Escape key press on the dialog window or its installed controller.
    - Pump the GTK main loop long enough for the callback path to run.
  - Expect:
    - The accessor returns `None`.
    - The cancel callback flag remains `false`.
  - Mocks/fixtures:
    - A shared boolean flag.
  - Existing behavior to preserve:
    - The dialog still builds normally and exposes its buttons.

## Implementation Instructions

1. Add a boolean state field to the discard dialog content widget that tracks whether Escape closing is enabled.
2. Add a `with_esc_closable(bool)` builder method on `AkhDiscardDialog` and an internal helper on the content widget to set the flag.
3. Change the dialog constructor so it no longer installs the Escape controller unconditionally.
4. Only attach the Escape key controller when the flag is enabled.
5. Keep the cancel button and the Escape key using the same cancel path.
6. Update the discard-dialog tests so they assert the default-disabled and explicit-enabled states.

## Acceptance Criteria

- [x] `AkhDiscardDialog` defaults to not closing on Escape.
- [x] `AkhDiscardDialog` exposes a `with_esc_closable(bool)` builder method.
- [x] The Escape controller is only installed when Escape closing is enabled.
- [x] The unit tests cover the default-disabled and explicit-enabled states.

## Out of Scope

- Do not update any discard-dialog call sites.
- Do not change the cancel, discard, or save button labels.
- Do not change the discard dialog window chrome or layout.
- Do not alter the error dialog.

# Verification

Run these checks after implementing this ticket:

1. Run the discard-dialog unit tests:
   `cargo test ui::blueprint::discard_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
