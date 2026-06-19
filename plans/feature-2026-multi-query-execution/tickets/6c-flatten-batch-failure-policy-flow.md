# Ticket: Flatten the batch failure-policy flow

Depends on: `tickets/2c-add-failure-policy-contract.md`, `tickets/2d-apply-batch-failure-policy.md`

## Summary

`apply_batch_failure_policy_to_view_model(...)` in `src/app.rs` already implements the correct batch-failure behavior, but the function is hard to follow because the batch-failure checks, connection-section update, row updates, and queue-state checks are interleaved across several nested conditionals.

This ticket keeps the same behavior but restructures the function so the batch-failure path is easier to read and maintain.

## Current Behavior

`apply_batch_failure_policy_to_view_model(...)` mixes several responsibilities in one block:

- deciding whether the failure is batch-fatal
- collecting the names of queued rows that should be skipped
- updating the connection section status
- updating the failed query row
- marking the remaining queued rows as skipped
- returning whether any pending batch work remains

That flow works, but it uses repeated `matches!(...)` checks and nested conditionals that are difficult to reason about.

## Desired Behavior

After this ticket lands:

- `apply_batch_failure_policy_to_view_model(...)` must still update the popup state for both `FailBatch` and `FailOnlyThisQuery` failures.
- The function must be rewritten so the batch-failure and connection-section steps read top-down instead of as a nested conditional chain.
- The behavior for failed rows, skipped rows, connection status text, and the returned `bool` must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Refactor `apply_batch_failure_policy_to_view_model(...)` to compute the batch-failure branch once and reuse that result.
  2. Split the connection-section update and row-status update into smaller private helpers if needed to make the main function read top-down.
  3. Preserve the current failure semantics and the returned `bool` exactly.

### Types, Classes, and Functions

#### Update

- `apply_batch_failure_policy_to_view_model(...)` in `src/app.rs`
  - Kind: function
  - Current signature: `fn apply_batch_failure_policy_to_view_model(report_queries: &[ReportQuery], pending_execution_batches: &mut HashMap<(u64, u64, String), VecDeque<usize>>, query_execution_batch_state: &mut Option<QueryExecutionBatchViewModelV1>, report_id: u64, execution_token: u64, connection_name: &str, query_name: &str, failure_policy: QueryExecutionFailurePolicyV1, message: &str) -> bool`
  - New signature: unchanged
  - Required changes:
    1. Compute the batch-fatal branch once instead of repeating `matches!` checks throughout the function.
    2. Restructure the connection-section and query-row updates so the function reads in clear sequential steps.
    3. Keep the row status changes, skipped-row logic, and returned `bool` unchanged.

### Tests

None. Existing `app::tests` already cover the batch-failure behavior and should continue to pass unchanged.

## Implementation Instructions

1. Refactor the function so the batch-failure decision is stored in a local boolean and reused.
2. If helper functions make the control flow clearer, keep them private to `src/app.rs`.
3. Do not change the logic that marks rows failed or skipped.
4. Do not change the logic that updates connection status text.
5. Do not change the return value contract.

## Acceptance Criteria

- [x] The batch failure policy logic is easier to read without changing behavior.
- [x] Batch-fatal failures still mark the remainder of the current connection batch as skipped.
- [x] Query-specific failures still leave later queries eligible to run.

## Out of Scope

- Do not change the failure policy contract.
- Do not change backend execution behavior.
- Do not change the popup layout.
- Do not change any user-facing copy.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted app tests:
   `cargo test app::tests -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
