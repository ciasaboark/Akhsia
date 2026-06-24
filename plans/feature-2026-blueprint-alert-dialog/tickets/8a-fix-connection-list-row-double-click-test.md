# Ticket: Fix the connection-list-row double-click test to use the GTK test harness

Depends on: None

Plain English: the connection-list-row unit test currently calls `gtk::init()` manually, and that pattern can panic when the GTK test suite runs multiple tests in the same process. The test needs to use the GTK test harness directly so the row can be constructed and its double-click callback can be verified without risking a main-thread initialization abort.

This ticket fixes the row test so it is safe to run alongside the rest of the GTK unit tests and still proves the row double-click signal path works.

## Summary

The failing test in `src/ui/blueprint/manage_connections/connection_list_row/mod.rs` currently initializes GTK manually inside the test body. That is fragile when the full suite runs in parallel and can trigger `GTK may only be used from the main thread`.

Update the test to use `#[gtk::test]` and remove the manual `gtk::init()` branch. Keep the row construction and double-click assertion coverage intact so the test still verifies the callback fires exactly once and the selected-row CSS class remains unchanged.

## Current Behavior

The test function `forwards_double_click_activation_to_the_row_callback` uses:

- `if !gtk::is_initialized() { gtk::init().unwrap(); }`

That ad hoc initialization is what makes the test sensitive to GTK thread state when the suite runs with other GTK tests. The test can panic before it reaches the row callback assertions.

## Desired Behavior

After this change:

- The test must run under `#[gtk::test]`.
- The test must not call `gtk::init()` directly.
- The test must still construct `AkhConnectionListRow`, connect a double-click callback, emit the double-click test path, and assert that the callback fires exactly once.
- The test must still assert that the row keeps the selected-row CSS class after the double-click path runs.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  1. Change the `forwards_double_click_activation_to_the_row_callback` test to use `#[gtk::test]` instead of `#[test]`.
  2. Remove the manual `gtk::is_initialized()` and `gtk::init().unwrap()` branch from that test.
  3. Keep the callback count assertion and the selected-row CSS class assertion unchanged.

### Types, Classes, and Functions

#### Update

- `forwards_double_click_activation_to_the_row_callback` in `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  - Kind: test
  - Current signature: `fn forwards_double_click_activation_to_the_row_callback()`
  - New signature: unchanged except for the `#[gtk::test]` attribute
  - Required changes:
    1. Remove the manual GTK initialization branch from the test body.
    2. Keep the callback wiring, `emit_double_clicked_for_test()` call, and assertions intact.
    3. Make the test run entirely under the GTK test harness.
  - Behavior to preserve:
    - The row double-click callback must still be asserted to run exactly once.
    - The selected-row CSS class must still be asserted to remain present.

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/connection_list_row/mod.rs`
  - Existing test name: `forwards_double_click_activation_to_the_row_callback`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Convert the test to `#[gtk::test]`.
    2. Remove the `gtk::init()` fallback logic.
    3. Keep the double-click activation and CSS assertions unchanged.
  - Expect:
    - The test passes when run with the rest of the GTK unit tests.
  - Existing behavior to preserve:
    - The row still emits the activation callback once and keeps the selected styling.

## Implementation Instructions

1. Update the test function in `src/ui/blueprint/manage_connections/connection_list_row/mod.rs` to use `#[gtk::test]`.
2. Remove the manual initialization branch that calls `gtk::init().unwrap()`.
3. Keep the row creation, callback wiring, `emit_double_clicked_for_test()` call, and assertions exactly as they are unless a small mechanical edit is needed for the harness attribute.
4. Do not change the row widget implementation or the double-click handler logic in this ticket.

## Acceptance Criteria

- [ ] The connection-list-row double-click test no longer calls `gtk::init()` manually.
- [ ] The connection-list-row double-click test runs under `#[gtk::test]`.
- [ ] The test still verifies the double-click callback fires exactly once.
- [ ] The test still verifies the selected-row CSS class remains present.

## Out of Scope

- Do not change the connection list row widget implementation.
- Do not change the row double-click callback behavior.
- Do not modify any other GTK tests in this ticket.
- Do not change build or test configuration.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted row test:
   `cargo test ui::blueprint::manage_connections::connection_list_row::tests::forwards_double_click_activation_to_the_row_callback -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
