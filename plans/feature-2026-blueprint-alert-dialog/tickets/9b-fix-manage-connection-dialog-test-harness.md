# Ticket: Fix the manage-connections dialog GTK test harness

Depends on: None

Plain English: the manage-connections dialog test still falls back to manual `gtk::init()` and a source-string check when GTK is not already initialized. That keeps the dialog test brittle and still allows the full suite to abort on the GTK main-thread panic. The test should run directly under the GTK test harness and prove the actual dialog content is wired correctly.

This ticket is limited to the dialog test body. It does not change the dialog implementation itself.

## Summary

The test `constructs_manage_dialog_with_split_view_sidebar_and_content_area` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs` currently performs a manual GTK initialization check and a source-string fallback branch. That fallback branch skips the real widget verification when GTK is not already initialized.

Update the test to use `#[gtk::test]` directly and remove the manual GTK initialization / source-string fallback path. Keep the existing assertions that prove the dialog window, split view, sidebar, content host, and callbacks are wired correctly.

## Current Behavior

The test currently:

- checks `gtk::init().is_ok()`
- falls back to `include_str!("mod.rs")` if GTK is not initialized
- returns early instead of exercising the real widget in that fallback case

That means the test does not always verify the actual Blueprint-backed dialog, and it can contribute to GTK initialization conflicts when the suite runs multiple GTK tests in one process.

## Desired Behavior

After this change:

- The test must run under `#[gtk::test]`.
- The test must not call `gtk::init()` manually.
- The test must always construct `AkhManageConnectionDialog` against the real widget.
- The test must still verify the dialog window title, child attachment, split view wiring, sidebar wiring, content host wiring, selected connection id, and callback forwarding behavior.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  1. Change the `constructs_manage_dialog_with_split_view_sidebar_and_content_area` test to use `#[gtk::test]` instead of `#[test]`.
  2. Remove the `gtk::init().is_ok()` conditional and the `include_str!("mod.rs")` fallback branch.
  3. Keep the window, split-view, callback, and content assertions intact.

### Types, Classes, and Functions

#### Update

- `constructs_manage_dialog_with_split_view_sidebar_and_content_area` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: test
  - Current signature: `fn constructs_manage_dialog_with_split_view_sidebar_and_content_area()`
  - New signature: unchanged except for the `#[gtk::test]` attribute
  - Required changes:
    1. Remove the manual GTK initialization fallback branch.
    2. Keep the dialog construction, callback wiring, and widget assertions intact.
    3. Make the test run entirely under the GTK test harness.
  - Behavior to preserve:
    - The dialog must still expose the split-view shell, sidebar, and content pane.
    - The action button callbacks must still be asserted on the real widget.

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Existing test name: `constructs_manage_dialog_with_split_view_sidebar_and_content_area`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Convert the test to `#[gtk::test]`.
    2. Remove the `gtk::init()` fallback logic.
    3. Keep the dialog wiring and widget assertions unchanged.
  - Expect:
    - The manage-connections dialog test passes under the GTK test harness and exercises the real widget.
  - Existing behavior to preserve:
    - The split-view shell and callbacks remain covered by the test.

## Implementation Instructions

1. Update the dialog test in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs` to use `#[gtk::test]`.
2. Remove the manual `gtk::init()` detection and the source-string fallback branch.
3. Keep the dialog construction, button callback assertions, and child-property assertions exactly as they are unless a small mechanical edit is needed for the GTK test harness attribute.
4. Do not change the dialog implementation, Blueprint template, or callback wiring in this ticket.

## Acceptance Criteria

- [ ] The manage-connections dialog test no longer calls `gtk::init()` manually.
- [ ] The manage-connections dialog test no longer falls back to source-string inspection.
- [ ] The test runs under `#[gtk::test]` against the real widget.
- [ ] The test still verifies the split-view and callback wiring.

## Out of Scope

- Do not change the manage-connections dialog implementation.
- Do not change the Blueprint template.
- Do not alter the button callback behavior.
- Do not modify any other GTK tests in this ticket.
- Do not change build or test configuration.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted dialog test:
   `cargo test ui::blueprint::manage_connections::manage_connection_dialog::tests::constructs_manage_dialog_with_split_view_sidebar_and_content_area -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
