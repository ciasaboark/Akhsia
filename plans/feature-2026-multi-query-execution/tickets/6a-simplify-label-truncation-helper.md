# Ticket: Simplify the batch label truncation helper

Depends on: `tickets/1e-add-label-truncation-helper.md`

## Summary

`truncate_connection_and_query_label(...)` already behaves correctly, but the current implementation clones the truncated strings again when building the return value and carries an unused local closure. That makes the helper harder to read without changing its output.

This ticket removes the unnecessary cloning and dead local logic while preserving the existing truncation order and display text.

## Current Behavior

`truncate_connection_and_query_label(...)` in `src/query_execution/batch.rs` converts the input names into owned `String` values, truncates them in place, and then clones both strings again when constructing `QueryExecutionBatchLabelV1`. The helper also declares a `needs_truncation` closure that is not used.

## Desired Behavior

After this ticket lands:

- `truncate_connection_and_query_label(...)` must return the truncated strings directly without cloning them again at the end.
- Any unused local truncation helper in the function must be removed.
- The connection-first truncation order, alternating truncation behavior, and display text format must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/query_execution/batch.rs`
  1. Update `truncate_connection_and_query_label(...)` so it moves the final truncated `String` values into `QueryExecutionBatchLabelV1` instead of cloning them.
  2. Remove the unused `needs_truncation` local if it remains unused after the refactor.
  3. Keep the existing truncation thresholds and ellipsis behavior unchanged.

### Types, Classes, and Functions

#### Update

- `truncate_connection_and_query_label(...)` in `src/query_execution/batch.rs`
  - Kind: function
  - Current signature: `pub(crate) fn truncate_connection_and_query_label(connection_name: &str, query_name: &str, available_character_budget: usize) -> QueryExecutionBatchLabelV1`
  - New signature: unchanged
  - Required changes:
    1. Move the final truncated connection and query strings into the returned label struct instead of cloning them.
    2. Remove unused local truncation helpers that are no longer needed after the refactor.
    3. Preserve the existing truncation rules and display formatting exactly.

### Tests

None. Existing unit tests in `src/query_execution/batch.rs` already cover the helper's behavior and should continue to pass unchanged.

## Implementation Instructions

1. Update `truncate_connection_and_query_label(...)` so the final `QueryExecutionBatchLabelV1` is built from moved `String` values.
2. Remove any dead local helper logic that no longer serves the truncation algorithm.
3. Do not change the order in which connection and query names are truncated.
4. Do not change the returned display text format.

## Acceptance Criteria

- [x] The helper no longer clones the truncated strings when building the return value.
- [x] The helper still truncates connection names before query names.
- [x] The existing label formatting behavior remains unchanged.

## Out of Scope

- Do not change the public `QueryExecutionBatchLabelV1` fields.
- Do not change the truncation thresholds.
- Do not change the ellipsis style.
- Do not add new label features.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted batch tests:
   `cargo test query_execution::batch -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
