# Ticket: Fix the sidebar double-click GTK test harness

Depends on: None

Plain English: the sidebar double-click test still falls back to manual `gtk::init()` and a source-string check when GTK is not already initialized. That pattern keeps the test brittle and contributes to the full-suite GTK abort. The test should use the GTK harness directly and still prove that double-clicking a row emits one edit request.

This ticket is limited to that one test. It does not change the sidebar widget implementation.

## Summary

The test `forwards_double_click_edit_request_to_the_sidebar_callback` in `src/ui/blueprint/manage_connections/sidebar/mod.rs` currently uses a manual GTK initialization branch and falls back to checking the source text when GTK is unavailable. That means the real row double-click behavior is not always exercised under the GTK test harness.

Update the test to use `#[gtk::test]` directly and remove the fallback branch. Keep the existing assertion that a double-click on the selected row triggers exactly one edit request.

## Current Behavior

The test currently:

- checks `gtk::init().is_ok()`
- falls back to `include_str!("mod.rs")` if GTK is not initialized
- returns early instead of exercising the row widget in that fallback case

That makes the test brittle and leaves a manual GTK initialization path in the suite.

## Desired Behavior

After this change:

- The test must run under `#[gtk::test]`.
- The test must not call `gtk::init()` manually.
- The test must always construct `AkhConnectionSidebar` against the real widget.
- The test must still verify that double-clicking the selected row emits exactly one edit request.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  1. Change the `forwards_double_click_edit_request_to_the_sidebar_callback` test to use `#[gtk::test]` instead of `#[test]`.
  2. Remove the `gtk::init().is_ok()` conditional and the `include_str!("mod.rs")` fallback branch.
  3. Keep the sidebar construction and double-click assertion intact.

### Types, Classes, and Functions

#### Update

- `forwards_double_click_edit_request_to_the_sidebar_callback` in `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Kind: test
  - Current signature: `fn forwards_double_click_edit_request_to_the_sidebar_callback()`
  - New signature: unchanged except for the `#[gtk::test]` attribute
  - Required changes:
    1. Remove the manual GTK initialization fallback branch.
    2. Keep the sidebar construction and `emit_double_clicked_for_test()` call intact.
    3. Keep the edit-request callback assertion intact.
  - Behavior to preserve:
    - The test must still prove that a double-click on the row emits one edit request.

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Existing test name: `forwards_double_click_edit_request_to_the_sidebar_callback`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Convert the test to `#[gtk::test]`.
    2. Remove the `gtk::init()` fallback logic.
    3. Keep the row construction and edit-request assertion unchanged.
  - Expect:
    - The sidebar double-click test passes under the GTK test harness and exercises the real widget.
  - Existing behavior to preserve:
    - The selected row still emits exactly one edit request when double-clicked.

## Implementation Instructions

1. Update the sidebar test in `src/ui/blueprint/manage_connections/sidebar/mod.rs` to use `#[gtk::test]`.
2. Remove the manual `gtk::init()` detection and the source-string fallback branch.
3. Keep the sidebar construction, callback wiring, `emit_double_clicked_for_test()` call, and assertion exactly as they are unless a small mechanical edit is required for the GTK test harness attribute.
4. Do not change the sidebar implementation, row widget implementation, or edit-request behavior in this ticket.

## Acceptance Criteria

- [ ] The sidebar double-click test no longer calls `gtk::init()` manually.
- [ ] The sidebar double-click test no longer falls back to source-string inspection.
- [ ] The test runs under `#[gtk::test]` against the real widget.
- [ ] The test still verifies that a double-click emits exactly one edit request.

## Out of Scope

- Do not change the sidebar widget implementation.
- Do not change the row widget implementation.
- Do not alter the edit-request behavior.
- Do not modify any other GTK tests in this ticket.
- Do not change build or test configuration.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted sidebar test:
   `cargo test ui::blueprint::manage_connections::sidebar::tests::forwards_double_click_edit_request_to_the_sidebar_callback -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
