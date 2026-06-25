# Ticket: Verify disabled error-dialog Escape handling ignores keypresses

Depends on: `tickets/4a-error-dialog-escape-keypress-enabled.md`

## Summary

Add a test that proves the dialog-window keypress listener forwards only unmodified `gdk::Key::Escape` to `handle_escape_keypress()`, and that an `AkhErrorDialog` built with `with_esc_closable(false)` ignores Escape and does not invoke the close callback.

This ticket only covers the disabled Escape path for the error dialog.

## Current Behavior

`src/ui/blueprint/error_dialog/mod.rs` has a test that checks the default Escape-enabled state and another that checks the disable flag, but neither one proves the dialog-window listener and `handle_escape_keypress()` combination ignores unmodified Escape while disabled.

## Desired Behavior

The error dialog must have a unit test that:

- builds the dialog with `with_esc_closable(false)`
- registers a close callback that flips a shared boolean flag
- verifies the dialog-window listener would forward only unmodified `gdk::Key::Escape`
- calls `handle_escape_keypress()` directly after that verification
- verifies the close callback does not run
- verifies the dialog remains open until explicitly closed by the test

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Add or replace the current disabled Escape coverage so it proves the dialog-window listener only forwards unmodified `Escape` to `handle_escape_keypress()`.
  2. Keep the rest of the error dialog implementation unchanged.

### Types, Classes, and Functions

#### Update

- `escape_closing_can_be_disabled()` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: test
  - Current signature: `fn escape_closing_can_be_disabled()`
  - New signature: unchanged
  - Required changes:
    1. Simulate a real Escape keypress with Escape closing disabled.
    2. Assert that the close callback does not run.
    3. Assert that the dialog remains open until the test closes it explicitly.
  - Behavior to preserve:
    - The dialog still reports Escape closing as disabled.

### Tests

#### Update

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Existing test name: `escape_closing_can_be_disabled`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Build the dialog with `with_esc_closable(false)`.
    2. Register a close callback that flips a shared boolean flag.
    3. Verify the dialog-window keypress listener only forwards `gdk::Key::Escape` with no modifiers.
    4. Call `handle_escape_keypress()` directly.
    4. Assert the callback flag remains `false`.
  - Expect:
    - Escape does nothing when Escape closing is disabled.
  - Existing behavior to preserve:
    - The dialog remains closable through the standard non-Escape path so the test can clean up.

## Implementation Instructions

1. Keep the error-dialog API unchanged.
2. Update the disabled Escape test so it proves the window listener only forwards unmodified `Escape` to `handle_escape_keypress()`.
3. Use a short, fail-fast loop or equivalent GTK test helper so the test does not hang if the callback never fires.

## Acceptance Criteria

- [x] The disabled Escape-path test verifies the window listener forwards unmodified `Escape`.
- [x] The close callback does not run when Escape is pressed with Escape closing disabled.
- [x] The dialog stays open until the test closes it explicitly.

## Out of Scope

- Do not change the error dialog's builder API.
- Do not change the error dialog's default Escape setting.
- Do not change the discard dialog.
- Do not change any call sites.

# Verification

Run these checks after implementing this ticket:

1. Run the error-dialog unit tests:
   `cargo test ui::blueprint::error_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
