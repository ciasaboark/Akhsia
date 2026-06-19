# Ticket: Fix mixed-connection execution and opaque error cards

Depends on: `tickets/1a-add-connection-section-contract.md`, `tickets/1b-add-query-row-contract.md`, `tickets/1c-add-batch-view-model-and-limit.md`, `tickets/1d-add-connection-grouping-helper.md`, `tickets/1e-add-label-truncation-helper.md`, `tickets/2a-partition-execution-into-batches.md`, `tickets/2b-add-connection-batch-queue.md`, `tickets/2c-add-failure-policy-contract.md`, `tickets/2d-apply-batch-failure-policy.md`, `tickets/3a-build-batch-card-shell.md`, `tickets/3b-build-batch-query-rows.md`, `tickets/3c-wire-batch-card-into-overlay.md`, `tickets/3d-convert-gtk-tests-to-gtk-test.md`

## Summary

Mixed-connection reports must keep each query on its saved backend connection instead of flattening the whole report onto the active footer-selected connection. The execution save path must preserve per-query connection names when a report contains more than one distinct connection. In addition, the failed execution overlay should use an opaque background color so underlying report text does not bleed through the popup.

This ticket fixes the mixed-connection routing bug that prevents Snowflake and SQLite queries from running against their intended connections in the same report.

## Current Behavior

The current execution path prefers `OpenReportState.active_connection_name` for every query. That works for single-connection reports, but it flattens mixed-connection reports onto one backend and can send a Snowflake query through the SQLite backend.

The save path also rewrites the legacy top-level connection field from the first query, which can collapse a mixed report back into a single connection when the report is saved.

The failed overlay currently uses a blended error background color. In the mixed-connection failure case, the popup background can appear translucent enough that underlying report text bleeds through the card.

## Desired Behavior

After this ticket lands:

- If a report contains more than one distinct saved query connection, each query execution must use that query's saved `connection_name`.
- Single-connection reports must keep the current runtime footer-selection behavior unchanged.
- Saving a mixed-connection report must preserve each query's saved `connection_name` values and must not write a single top-level connection override back into the file.
- The failed execution overlay must use a solid opaque background color.
- The existing batch popup layout, row icons, and execution status text must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Update `execution_connection_name(report, query_index)` so mixed-connection reports ignore `active_connection_name` and use each query's saved `connection_name`.
  2. Update `report_definition_for_save(report)` so mixed-connection reports keep per-query connection names and do not persist a single top-level connection override.
  3. Add or update the helper that detects whether a report contains multiple distinct saved query connections.

- `src/ui/workspace/mod.rs`
  1. Change the `workspace-overlay-card-error` CSS rule so the popup background is opaque instead of using a blended/translucent error mix.
  2. Keep the existing border, shadow, and text styling unchanged.
  3. Do not change the batch-card shell layout or row widget structure.

- `src/app.rs` tests
  1. Add a regression test proving that mixed-connection reports use each query's saved connection when executing.
  2. Add a regression test proving that saving a mixed-connection report preserves the per-query connection names.
  3. Keep the existing single-connection footer-selection tests unchanged.

### Types, Classes, and Functions

#### Update

- `execution_connection_name(report, query_index)` in `src/app.rs`
  - Kind: function
  - Current signature: `fn execution_connection_name(report: &OpenReportState, query_index: usize) -> Option<String>`
  - New signature: unchanged
  - Required changes:
    1. Detect whether `report.report.queries` contains more than one distinct non-empty `connection_name`.
    2. For mixed-connection reports, return the query's saved `connection_name` without using `report.active_connection_name`.
    3. Preserve the existing single-connection runtime footer-selection behavior.

- `report_definition_for_save(report)` in `src/app.rs`
  - Kind: function
  - Current signature: `fn report_definition_for_save(report: &OpenReportState) -> ReportDefinition`
  - New signature: unchanged
  - Required changes:
    1. Preserve the current active footer connection override for single-connection reports.
    2. Leave mixed-connection query connection names unchanged when saving.
    3. Do not write a single top-level `connection_name` for mixed-connection reports.

- `workspace-overlay-card-error` CSS in `src/ui/workspace/mod.rs`
  - Kind: CSS rule
  - Required changes:
    1. Replace the blended error background with an opaque background color.
    2. Preserve the existing border and shadow treatment.
    3. Leave the base `workspace-overlay-card` styling unchanged.

#### Create

- `report_has_multiple_query_connections(report: &ReportDefinition) -> bool` in `src/app.rs`
  - Kind: function
  - Signature: `fn report_has_multiple_query_connections(report: &ReportDefinition) -> bool`
  - Visibility/export: private
  - Inputs: a report definition with zero or more saved queries
  - Output/return value: `true` when the report contains at least two distinct non-empty query connection names; otherwise `false`
  - Behavior:
    - Ignore blank or whitespace-only connection names.
    - Treat repeated uses of the same connection name as a single connection.
    - Return `false` when the report has zero queries or only one distinct query connection.
  - Errors/exceptions:
    - Must not throw
  - Usage:
    - Called by `execution_connection_name(report, query_index)` and `report_definition_for_save(report)` to decide whether runtime overrides are safe.

### Tests

#### Update

- Test file: `src/app.rs`
  - Existing test name: `execution_connection_name_prefers_runtime_footer_selection`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Leave the existing single-connection footer-selection assertion in place.
    2. Keep the test focused on single-connection behavior.
  - Expect:
    - Single-connection reports still use the runtime footer-selected connection.
  - Existing behavior to preserve:
    - Footer selection still works for single-connection reports.

- Test file: `src/app.rs`
  - Existing test name: `report_definition_for_save_applies_runtime_connection_to_query_entries`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Leave the existing single-connection save override assertion in place.
    2. Keep the test focused on single-connection behavior.
  - Expect:
    - Single-connection reports still save the runtime footer-selected connection into each query.
  - Existing behavior to preserve:
    - Saving a single-connection report still persists the runtime connection override.

#### Create

- Test file: `src/app.rs`
  - Test name: `execution_connection_name_prefers_saved_query_connections_for_mixed_reports`
  - Test type: unit
  - Setup:
    - Build an open report whose queries use at least two different saved connection names.
    - Set `active_connection_name` to a different value so the test proves the runtime footer override is ignored for mixed reports.
  - Action:
    - Call `execution_connection_name(&open_report, index)` for at least two queries in the mixed report.
  - Expect:
    - Each query returns its own saved connection name.
    - The runtime footer-selected connection is ignored for mixed reports.
  - Mocks/fixtures:
    - Use the existing `report_with_queries(...)` and `connected_report_query(...)` helpers already present in the app tests.
  - Existing behavior to preserve:
    - The single-connection footer-selection test must continue to pass.

- Test file: `src/app.rs`
  - Test name: `report_definition_for_save_preserves_mixed_query_connections`
  - Test type: unit
  - Setup:
    - Build an open report whose queries use at least two different saved connection names.
    - Set `active_connection_name` to a different value.
  - Action:
    - Call `report_definition_for_save(&open_report)`.
  - Expect:
    - The saved report keeps the per-query connection names unchanged.
    - The top-level `connection_name` is `None` for the mixed report.
  - Mocks/fixtures:
    - Use the existing `report_with_queries(...)` and `connected_report_query(...)` helpers already present in the app tests.
  - Existing behavior to preserve:
    - The single-connection save override test must continue to pass.

## Implementation Instructions

1. In `src/app.rs`, add a small helper that detects whether a report contains multiple distinct saved query connections.
2. Update `execution_connection_name(report, query_index)` to use the helper so mixed reports execute each query on its own backend connection.
3. Update `report_definition_for_save(report)` to preserve mixed per-query connections on save and only apply the runtime footer override for single-connection reports.
4. In `src/ui/workspace/mod.rs`, change the error overlay CSS class so the popup background is a solid opaque color.
5. Add regression tests in `src/app.rs` for mixed-connection execution and mixed-connection save behavior.
6. Do not change the batch card layout, query row rendering, batch scheduling, or GTK test harness as part of this ticket.

## Acceptance Criteria

- [x] A report with two different saved query connections executes each query against its own saved connection.
- [x] A single-connection report still uses the runtime footer-selected connection exactly as before.
- [x] Saving a mixed-connection report preserves the distinct query connection names on disk.
- [x] The failed overlay popup uses an opaque solid background and no longer shows the report text bleeding through the card.

## Out of Scope

- Do not redesign the batch popup layout.
- Do not change the query status icons.
- Do not change the batch scheduling or connection queue policy.
- Do not add caching or cancellation behavior.
- Do not change the GTK test harness.
- Do not modify unrelated report editing behavior.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted app tests:
   `cargo test app::tests -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

3. Perform a manual UI check:
   - Start the app with `cargo run --bin akhsia`.
   - Open a report that has at least two queries saved against different database connections.
   - Trigger report execution.
   - Confirm the popup shows one row per connection and that the Snowflake query is not routed through the SQLite backend.
   - Trigger a failing execution state and confirm the overlay card background is solid and opaque, not transparent.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
