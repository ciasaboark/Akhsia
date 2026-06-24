# Ticket: Verify enabled error-dialog Escape handling through the helper

Depends on: None

## Summary

Replace the weak error-dialog Escape coverage with a test that proves the dialog-window keypress listener forwards only unmodified `gdk::Key::Escape` to `handle_escape_keypress()`, and that an `AkhErrorDialog` built with `with_esc_closable(true)` closes via the cancel path when that helper is called.

This ticket only covers the enabled Escape path for the error dialog.

## Current Behavior

`src/ui/blueprint/error_dialog/mod.rs` already exposes Escape-related builder and accessors, but the existing test only checks that the Escape controller exists and is typed correctly. It does not prove the dialog-window keypress listener forwards unmodified Escape to `handle_escape_keypress()`, and it does not prove that the cancel callback runs.

## Desired Behavior

The error dialog must have a unit test that:

- builds the dialog with `with_esc_closable(true)`
- registers a cancel callback that flips a shared boolean flag
- calls `handle_escape_keypress()` directly after verifying the dialog-window listener would forward unmodified Escape to it
- verifies the cancel callback runs
- verifies the dialog closes

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Add or replace the current Escape test so it proves the dialog-window listener forwards unmodified Escape to `handle_escape_keypress()`.
  2. Keep the rest of the error dialog implementation unchanged.

### Types, Classes, and Functions

#### Update

- `escape_closing_can_be_enabled_and_pressed()` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: test
  - Current signature: `fn escape_closing_can_be_enabled_and_pressed()`
  - New signature: unchanged
  - Required changes:
    1. Simulate a real Escape keypress instead of only checking that the controller exists.
    2. Assert that the cancel callback runs and the dialog closes.
  - Behavior to preserve:
    - The test still proves Escape closing is enabled explicitly.

### Tests

#### Update

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Existing test name: `escape_closing_can_be_enabled_and_pressed`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Build the dialog with `with_esc_closable(true)`.
    2. Register an `on_close` or `with_close_callback` path that flips a shared boolean flag.
    3. Verify the dialog-window keypress listener only forwards `gdk::Key::Escape` with no modifiers.
    4. Call `handle_escape_keypress()` directly.
    4. Assert the cancel/close callback flag becomes `true`.
  - Expect:
    - Escape closes the dialog when enabled.
  - Existing behavior to preserve:
    - The dialog remains able to close through its existing action path.

## Implementation Instructions

1. Keep the error-dialog API unchanged.
2. Update the enabled Escape test so it proves the window listener only forwards unmodified `Escape` to `handle_escape_keypress()`.
3. Use a short, fail-fast loop or equivalent GTK test helper so the test does not hang if the callback never fires.

## Acceptance Criteria

- [x] The enabled Escape-path test verifies the window listener forwards unmodified `Escape`.
- [x] The cancel callback runs when Escape is pressed.
- [x] The dialog closes when Escape is pressed with Escape closing enabled.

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
