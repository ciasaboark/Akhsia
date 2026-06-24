# Ticket: Fix the connection-details-action-bar test to use the GTK test harness

Depends on: None

Plain English: the connection-details-action-bar unit test currently falls back to manual `gtk::init()` and a source-string assertion when GTK is not already initialized. That pattern makes the test brittle and can contribute to suite-wide GTK threading issues. The widget test should run directly under the GTK test harness and assert the rendered button behavior the same way every time.

This ticket makes the action-bar test deterministic and safe to run with the rest of the GTK unit suite.

## Summary

The test `constructs_connection_details_action_bar_with_export_clone_edit_and_delete_buttons` in `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs` currently does a manual `gtk::init()` check and uses a source-text fallback when GTK initialization is unavailable.

Update the test to use `#[gtk::test]` directly. Keep the existing coverage that proves the action bar exposes the expected buttons, preserves the delete button styling, and forwards button clicks to the configured callbacks. Remove the fallback source-string branch so the test exercises the actual widget rather than a textual approximation.

## Current Behavior

The test currently:

- checks `gtk::init().is_ok()`
- falls back to reading `include_str!("mod.rs")` if GTK is not initialized
- returns early instead of exercising the widget in that fallback case

That means the test does not consistently verify the actual widget behavior under the same harness as the rest of the GTK suite, and it relies on manual GTK initialization logic that can conflict with other tests.

## Desired Behavior

After this change:

- The test must run under `#[gtk::test]`.
- The test must not call `gtk::init()` manually.
- The test must always construct `AkhConnectionDetailsActionBar` and verify the rendered buttons and callback wiring against the real widget.
- The test must still assert that the delete button uses the `destructive-action` CSS class and that the export, clone, edit, and delete callbacks each fire exactly once.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  1. Change the `constructs_connection_details_action_bar_with_export_clone_edit_and_delete_buttons` test to use `#[gtk::test]` instead of `#[test]`.
  2. Remove the `gtk::init().is_ok()` conditional and the `include_str!("mod.rs")` fallback branch.
  3. Keep the actual widget assertions, button label checks, CSS class checks, and click-count assertions intact.

### Types, Classes, and Functions

#### Update

- `constructs_connection_details_action_bar_with_export_clone_edit_and_delete_buttons` in `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  - Kind: test
  - Current signature: `fn constructs_connection_details_action_bar_with_export_clone_edit_and_delete_buttons()`
  - New signature: unchanged except for the `#[gtk::test]` attribute
  - Required changes:
    1. Remove the manual GTK initialization fallback branch.
    2. Keep the action bar construction, button inspection, and callback assertions on the real widget.
    3. Ensure the test no longer uses source-string inspection as a substitute for widget verification.
  - Behavior to preserve:
    - The export, clone, edit, and delete callbacks must still be asserted to fire exactly once.
    - The delete button must still be asserted to carry the `destructive-action` class.

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  - Existing test name: `constructs_connection_details_action_bar_with_export_clone_edit_and_delete_buttons`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Convert the test to `#[gtk::test]`.
    2. Remove the `gtk::init()` guard and fallback source-string branch.
    3. Keep the widget assertions and callback-count assertions unchanged.
  - Expect:
    - The test exercises the real Blueprint-backed action bar and passes under the GTK test harness.
  - Existing behavior to preserve:
    - The button set, destructive styling, and click forwarding remain covered.

## Implementation Instructions

1. Update the test function in `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs` to use `#[gtk::test]`.
2. Remove the manual `gtk::init()` detection and the source-string fallback branch.
3. Keep the widget assertions, button inspections, and callback counters intact.
4. Do not change the widget implementation or its callback wiring in this ticket.

## Acceptance Criteria

- [ ] The connection-details-action-bar test no longer calls `gtk::init()` manually.
- [ ] The connection-details-action-bar test no longer falls back to source-string inspection.
- [ ] The test runs under `#[gtk::test]` against the real widget.
- [ ] The test still verifies the button styling and callback counts.

## Out of Scope

- Do not change the action-bar widget implementation.
- Do not change the rendered button set.
- Do not alter the button callback behavior.
- Do not modify any other GTK tests in this ticket.
- Do not change build or test configuration.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted action-bar test:
   `cargo test ui::blueprint::manage_connections::connection_details_action_bar::tests::constructs_connection_details_action_bar_with_export_clone_edit_and_delete_buttons -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
