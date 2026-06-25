# Ticket: Strengthen the alert-dialog close-after-click test

Depends on: `tickets/7a-close-alert-dialog-after-actions.md`

## Summary

Plain English: the alert dialog already closes itself after a button click, but the current test does not actually prove it because the window is never shown before the button is clicked. Fix the test so it presents the dialog first, clicks each action button while the dialog is visible, and then proves that the window closes after the callback runs.

Keep the runtime behavior from `7a` unchanged. This ticket is only about making the alert-dialog test genuinely verify the close-after-click behavior instead of passing vacuously.

## Current Behavior

`src/ui/blueprint/alert_dialog/mod.rs` contains a unit test that clicks the cancel, primary, and secondary buttons and then checks `window.is_visible()`.

Because the dialog window is never presented before the click, the visibility assertion does not prove that the button click caused the window to close. The test can pass even if the close-after-click behavior regresses.

## Desired Behavior

After this change:

- The alert-dialog close-after-click test must present the dialog window before clicking any action button.
- The test must verify that the window is visible before the click.
- After each action button click, the test must verify that the window is no longer visible.
- The test must still verify the callback order and button role reassignability that it already covers.
- No runtime behavior change is required in this ticket; only the test should be strengthened.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Update the close-after-click unit test so it presents the dialog window before clicking cancel, primary, or secondary buttons.
  2. Add an assertion that the window is visible before each click so the close assertion is meaningful.
  3. Keep the existing callback-count assertions and button-reassignment coverage unchanged.

### Types, Classes, and Functions

#### Update

- `button_clicks_close_the_dialog_window` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: unit test
  - Required changes:
    1. Call `present()` on the dialog window before clicking each button.
    2. Assert the window is visible before the click.
    3. Assert the window is not visible after the click and any pending GTK events have been processed.

### Tests

#### Update

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Existing test name: `button_clicks_close_the_dialog_window`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Present the dialog window before clicking cancel, primary, and secondary buttons.
    2. Assert the window is visible before each click.
    3. Assert the window closes after each click.
  - Expect:
    - The test only passes when the close-after-click behavior is actually exercised.
  - Existing behavior to preserve:
    - The callback wiring and button existence assertions remain covered.

## Implementation Instructions

1. Update the existing close-after-click test in `src/ui/blueprint/alert_dialog/mod.rs`.
2. Call `present()` on the dialog window before the first click in each scenario.
3. Assert that the window is visible before the click so the test cannot pass vacuously.
4. After clicking each button, pump the GTK main context if necessary and assert that the window is no longer visible.
5. Do not change the alert dialog runtime implementation in this ticket.

## Acceptance Criteria

- [x] The alert-dialog close-after-click test presents the window before clicking buttons.
- [x] The test asserts the dialog is visible before the click and hidden after the click.
- [x] The test still covers cancel, primary, and secondary button dismissal.

## Out of Scope

- Do not change the runtime alert dialog button wiring.
- Do not change the Escape-key behavior in this ticket.
- Do not change the error dialog or discard dialog in this ticket.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted alert-dialog tests:
   `cargo test ui::blueprint::alert_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
