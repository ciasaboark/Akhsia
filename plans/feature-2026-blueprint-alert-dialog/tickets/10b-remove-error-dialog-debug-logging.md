# Ticket: Remove debug logging from the reusable error dialog

Depends on: None

## Summary

The reusable Blueprint error dialog still prints debug messages to stderr every time the action button is clicked. Those prints are not part of the product behavior and they clutter normal application output.

Remove the debug logging from the reusable error dialog close path while preserving the existing callback and close behavior.

## Current Behavior

In `src/ui/blueprint/error_dialog/mod.rs`, the `install_close_handler()` method still contains three `eprintln!` calls:

```rust
eprintln!("action button clicked");
eprintln!("close_callback called");
eprintln!("no close_callback");
```

Those messages run every time the action button is clicked. They are leftover debugging output and do not belong in the released application.

## Desired Behavior

After this change:

1. Clicking the error-dialog action button must still invoke the registered close callback when present.
2. Clicking the error-dialog action button must still close the dialog window.
3. Clicking the action button must not emit any debug output to stderr.
4. The Escape-key path and the other reusable dialog wrappers must continue to work exactly as they do today.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Remove the `eprintln!` debug lines from `install_close_handler()`.
  2. Preserve the existing callback invocation order.
  3. Preserve the `window.close()` call after the callback runs.

- `plans/feature-2026-blueprint-alert-dialog/README.md`
  1. Mark this ticket complete only after the implementation and verification pass.

### Types, Classes, and Functions

#### Update

- `install_close_handler()` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: method
  - Current signature: `fn install_close_handler(&self)`
  - New signature: unchanged
  - Required changes:
    1. Remove the debug `eprintln!` statements.
    2. Keep the close callback lookup and invocation intact.
    3. Keep the dialog close call intact.
  - Behavior to preserve:
    - The close callback still runs before the window closes.
    - Clicking the button still dismisses the dialog.

### Tests

#### Update

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Existing test name: locate the close-handler tests in the module and add coverage near them.
  - New test name: unchanged for existing tests; add one regression test if needed.
  - Test type: unit
  - Required changes:
    1. Add or update a test that clicks the action button and confirms the callback and close behavior still happen.
    2. Do not assert on stderr output.
    3. Keep the test focused on behavior rather than implementation details.
  - Expect:
    - The callback still runs.
    - The dialog still closes.
    - No debug output assertion is needed.
  - Existing behavior to preserve:
    - The existing Escape-key tests continue to cover the helper behavior.

## Implementation Instructions

1. Edit `src/ui/blueprint/error_dialog/mod.rs` only within the close-handler path and its directly related tests.
2. Do not change the callback ordering or the close semantics.
3. Do not alter the reusable alert or discard dialog wrappers.
4. Do not add new logging in place of the removed `eprintln!` calls.

## Acceptance Criteria

- [ ] Clicking the reusable error dialog action button no longer prints debug output to stderr.
- [ ] The action button still runs the registered close callback when one is set.
- [ ] The action button still closes the dialog window.
- [ ] Existing error-dialog tests continue to pass.

## Out of Scope

- Do not change the dialog title, icon, subtitle, or message layout.
- Do not change Escape-key behavior.
- Do not modify the reusable alert or discard dialog wrappers.
- Do not add new logging.
- Do not remove or weaken unrelated tests.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted error-dialog tests.
   `cargo test ui::blueprint::error_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the full unit suite.
   `cargo test`
   - Expect the command to exit successfully.

3. Run the project build.
   `cargo build`
   - Expect the command to exit successfully.

4. Manually verify the action-button behavior if needed.
   - Open one of the reusable error dialogs in the app.
   - Click the confirmation button.
   - Confirm the callback still runs and no debug output appears in the terminal.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
