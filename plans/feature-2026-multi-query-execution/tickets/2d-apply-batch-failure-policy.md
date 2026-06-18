# Ticket: Apply the batch failure policy

Depends on: `tickets/2c-add-failure-policy-contract.md`, `tickets/2b-add-connection-batch-queue.md`

## Summary

Update the app's failure handling so a batch-fatal failure only fails the remaining queries in the current connection-local batch and leaves other batches untouched. This ticket also makes SQLite failures batch-fatal by default so the app has one consistent fallback path when the driver cannot prove a query-only failure.

The current app still treats a failed query as a report-wide failure and clears the pending queue for the whole execution token. That is too broad for the new multi-query batch behavior.

## Current Behavior

`src/app.rs` still removes the single report-wide pending queue when a failure arrives and marks the active report execution as failed. `src/query_execution/sqlite.rs` also does not yet attach a batch failure policy to its failure updates.

## Desired Behavior

After this ticket lands:

- SQLite failures must always report `FailBatch`
- the app must inspect the failure policy on each failure update
- `FailBatch` must fail only the remaining queries in the same connection-local batch
- other connection batches must remain queued or runnable
- the batch view model must update its row statuses so the popup reflects the failure scope

## Implementation Inventory

### Files to Change

- `src/query_execution/sqlite.rs`
  1. Make SQLite failure updates use `QueryExecutionFailurePolicyV1::FailBatch`.
  2. Keep existing row streaming and success behavior unchanged.
  3. Add or update a small unit test that proves the failure policy is batch-fatal.

- `src/app.rs`
  1. Update `apply_execution_update` so it inspects `failure_policy`.
  2. On `FailBatch`, fail only the remainder of the current connection-local batch.
  3. Update `query_execution_batch_state` row statuses and connection status lines to reflect the failure outcome.

### Types, Classes, and Functions

#### Update

- `apply_execution_update` in `src/app.rs`
  - Kind: method
  - Current signature: `fn apply_execution_update(&mut self, event: ReportExecutionEvent, sender: &ComponentSender<Self>)`
  - New signature: unchanged
  - Required changes:
    1. Read the new failure policy from `ReportExecutionUpdate::Failed`.
    2. When the policy is `FailBatch`, mark the remaining queries in the current batch as failed or skipped, but do not touch other batches.
    3. Keep the success, running, and cancel paths unchanged except for the batch-view-model updates they need.
  - Behavior to preserve:
    - Stale execution-token filtering and the existing success-path result handling.

- `ReportExecutionUpdate::Failed` in `src/query_execution/mod.rs`
  - Kind: enum variant
  - Current signature: `Failed { host: String, message: String, failure_policy: QueryExecutionFailurePolicyV1 }`
  - New signature: unchanged
  - Required changes:
    1. Read the policy in the app failure path.
    2. Keep the host and message text unchanged.
    3. Do not change the other update variants.
  - Behavior to preserve:
    - The worker still reports the same human-readable failure message.

### Tests

#### Create

- Test file: `src/query_execution/sqlite.rs`
  - Test name: `sqlite_failures_report_batch_fatal_policy`
  - Test type: unit
  - Setup:
    - Trigger a deterministic SQLite failure path.
  - Action:
    - Inspect the failure update or helper result.
  - Expect:
    - The failure uses `QueryExecutionFailurePolicyV1::FailBatch`.
  - Mocks/fixtures:
    - A minimal SQLite test fixture or deterministic failure helper.
  - Existing behavior to preserve:
    - Existing SQLite success-path behavior stays intact.

- Test file: `src/app.rs`
  - Test name: `apply_execution_update_fails_only_the_current_batch_for_batch_fatal_errors`
  - Test type: unit
  - Setup:
    - Create an open report with two independent connection batches.
  - Action:
    - Apply a batch-fatal failure event for one batch.
  - Expect:
    - Only the affected batch is failed.
    - The other batch remains eligible to continue.
  - Mocks/fixtures:
    - Minimal report and execution state fixtures.
  - Existing behavior to preserve:
    - Non-failure execution updates still work.

## Implementation Instructions

1. Make SQLite failures batch-fatal first so the app has one safe fallback behavior.
2. Update the app failure path so it only fails the remaining queries in the current batch.
3. Keep other batches independent and preserve the existing success-path behavior.
4. Update the batch view model row statuses so the popup reflects the batch-fatal outcome.

## Acceptance Criteria

- [ ] SQLite failures default to `FailBatch`.
- [ ] A batch-fatal failure only fails the remaining queries in the same batch.
- [ ] A separate batch is not affected by the failure.
- [ ] The batch-failure tests pass.

## Out of Scope

- Do not change the popup UI yet.
- Do not change the query grouping helpers yet.
- Do not add a user-facing setting for failure policy yet.
- Do not change SQL generation or parameter binding.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted SQLite and app tests:
   `cargo test query_execution::sqlite -- --nocapture`
   `cargo test app:: -- --nocapture`
   - Expect both commands to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
