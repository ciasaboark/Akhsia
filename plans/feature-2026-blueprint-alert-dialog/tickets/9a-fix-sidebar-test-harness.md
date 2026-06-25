# Ticket: Fix the manage-connections sidebar GTK test harness

Depends on: None

Plain English: the manage-connections sidebar still has one unit test that initializes GTK manually and can abort the full suite with a main-thread panic. This ticket makes that test use the GTK test harness directly so the sidebar can still prove its selection-update behavior without causing the rest of the suite to fail.

This is the last remaining GTK harness cleanup in the branch. It should be a narrow test-only fix.

## Summary

The test `set_selected_connection_id_updates_row_selection_without_rebuilding_rows` in `src/ui/blueprint/manage_connections/sidebar/mod.rs` still calls `gtk::init()` inside the test body when GTK is not already initialized. That pattern is fragile when the suite runs multiple GTK tests in one process and has already caused the branch-wide `cargo test` run to abort with `GTK may only be used from the main thread`.

Update only that test to use `#[gtk::test]` and remove the manual GTK initialization branch. Keep the rest of the test intact so it still proves that changing the selected connection id updates the row styling in place without rebuilding the row widgets.

## Current Behavior

The sidebar test currently:

- checks `if !gtk::is_initialized()`
- calls `gtk::init().unwrap()` when GTK is not already initialized
- proceeds to construct the sidebar and verify row identity and CSS state

That manual GTK initialization can conflict with other GTK tests in the same process and abort the suite before the assertion logic completes.

## Desired Behavior

After this change:

- The test must run under `#[gtk::test]`.
- The test must not call `gtk::init()` directly.
- The test must still construct `AkhConnectionSidebar` with the sample profiles and selected id.
- The test must still verify that changing the selected connection id keeps the same row widget instances alive.
- The test must still verify that the selected CSS class moves from the first row to the second row.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  1. Change the `set_selected_connection_id_updates_row_selection_without_rebuilding_rows` test to use `#[gtk::test]` instead of `#[test]`.
  2. Remove the manual `gtk::is_initialized()` and `gtk::init().unwrap()` branch from that test.
  3. Keep the row identity checks, CSS class checks, and selection update assertions unchanged.

### Types, Classes, and Functions

#### Update

- `set_selected_connection_id_updates_row_selection_without_rebuilding_rows` in `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Kind: test
  - Current signature: `fn set_selected_connection_id_updates_row_selection_without_rebuilding_rows()`
  - New signature: unchanged except for the `#[gtk::test]` attribute
  - Required changes:
    1. Remove the manual GTK initialization branch from the test body.
    2. Keep the sidebar construction and row identity assertions intact.
    3. Keep the selected-row CSS class assertions intact.
  - Behavior to preserve:
    - The same `AkhConnectionListRow` instances must still be present before and after the selection change.
    - The selected CSS class must still move from the originally selected row to the newly selected row.

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  - Existing test name: `set_selected_connection_id_updates_row_selection_without_rebuilding_rows`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Convert the test to `#[gtk::test]`.
    2. Remove the `gtk::init()` fallback logic.
    3. Keep the row identity and CSS assertions unchanged.
  - Expect:
    - The sidebar selection-update test passes when run with the rest of the GTK unit tests.
  - Existing behavior to preserve:
    - Selection changes should continue to update styling in place without rebuilding rows.

## Implementation Instructions

1. Update the sidebar test in `src/ui/blueprint/manage_connections/sidebar/mod.rs` to use `#[gtk::test]`.
2. Remove the manual `gtk::is_initialized()` and `gtk::init().unwrap()` branch from `set_selected_connection_id_updates_row_selection_without_rebuilding_rows`.
3. Keep the sidebar construction, row pointer identity checks, and CSS class assertions exactly as they are unless a small mechanical edit is required for the GTK test harness attribute.
4. Do not change the sidebar widget implementation, row rebuilding logic, or selection update behavior in this ticket.

## Acceptance Criteria

- [ ] The sidebar selection-update test no longer calls `gtk::init()` manually.
- [ ] The sidebar selection-update test runs under `#[gtk::test]`.
- [ ] The test still verifies that the same row widget instances remain alive after the selection change.
- [ ] The test still verifies that the selected CSS class moves to the newly selected row.

## Out of Scope

- Do not change the sidebar widget implementation.
- Do not change the row rebuilding logic.
- Do not change the selection update behavior.
- Do not modify any other GTK tests in this ticket.
- Do not change build or test configuration.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted sidebar test:
   `cargo test ui::blueprint::manage_connections::sidebar::tests::set_selected_connection_id_updates_row_selection_without_rebuilding_rows -- --nocapture`
   - Expect the command to exit successfully.

2. Run the full project unit test suite:
   `cargo test`
   - Expect the command to exit successfully with no GTK main-thread aborts.

3. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
