# Ticket: Add the batch view model and concurrency limit

Depends on: `tickets/1a-add-connection-section-contract.md`, `tickets/1b-add-query-row-contract.md`

## Summary

Add the batch view model that the popup UI will render, add the shared default concurrency constant, and store the batch view model on each open report. This ticket is the shared container that later backend and UI tickets will update and render.

The current codebase still stores only a single running/failure headline and detail pair on each open report. There is no shared batch view model or shared default concurrency constant for the multi-query execution flow.

## Current Behavior

Open reports still track execution with `ExecutionState::Running { headline, detail }` and `ExecutionState::Failed { headline, message, actions }`. There is no batch-specific view model on `OpenReportState`, and there is no shared imported constant for the default per-connection concurrency limit.

## Desired Behavior

After this ticket lands, the codebase must provide:

- one batch view model struct that carries the popup headline, the current status message, the connection sections, and the query rows
- one shared constant named `DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION` with value `3`
- one `OpenReportState` field that stores the current batch view model while a report execution is active

The batch view model must be backend/UI neutral and must be cloneable and debuggable.

## Implementation Inventory

### Files to Change

- `src/query_execution/batch.rs`
  1. Create `QueryExecutionBatchViewModelV1`.
  2. Create `DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION`.
  3. Add a unit test that constructs and clones one batch view model and checks the default concurrency constant.

- `src/query_execution/mod.rs`
  1. Re-export the batch view model and default concurrency constant so later backend and UI code can import them from `crate::query_execution`.

- `src/state/open_report_state.rs`
  1. Add `query_execution_batch_state: Option<QueryExecutionBatchViewModelV1>` to `OpenReportState`.
  2. Initialize the new field to `None` in `OpenReportState::new`.
  3. Preserve the existing execution state and query state behavior unchanged.

### Types, Classes, and Functions

#### Create

- `DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION` in `src/query_execution/batch.rs`
  - Kind: constant
  - Signature: `pub(crate) const DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION: usize = 3;`
  - Visibility/export: crate-visible
  - Behavior:
    - Serves as the hard-coded default per-connection concurrency limit for the backend scheduler.
    - Must not be duplicated in other modules.

- `QueryExecutionBatchViewModelV1` in `src/query_execution/batch.rs`
  - Kind: struct
  - Signature: `pub(crate) struct QueryExecutionBatchViewModelV1 { ... }`
  - Visibility/export: crate-visible
  - Fields:
    - `headline: String`
    - `status_message: String`
    - `connection_sections: Vec<QueryExecutionConnectionSectionV1>`
    - `query_rows: Vec<QueryExecutionQueryRowV1>`
  - Behavior:
    - Represents the complete data needed to render the multi-query execution card.
    - Must be cloneable and debuggable.

#### Update

- `OpenReportState` in `src/state/open_report_state.rs`
  - Kind: struct
  - Current signature: `pub(crate) struct OpenReportState { ... }`
  - New signature: unchanged except for one new field
  - Required changes:
    1. Add `query_execution_batch_state: Option<QueryExecutionBatchViewModelV1>`.
    2. Initialize the field to `None` in `OpenReportState::new`.
    3. Keep the rest of the runtime report state unchanged.
  - Behavior to preserve:
    - The existing execution state, query state, and report preview behavior must not change.

### Tests

#### Create

- Test file: `src/query_execution/batch.rs`
  - Test name: `batch_view_model_clones_cleanly_and_exports_the_default_limit`
  - Test type: unit
  - Setup:
    - Construct a `QueryExecutionBatchViewModelV1` with at least one connection section and one query row.
  - Action:
    - Clone the batch view model and assert the fields survive the copy.
    - Assert that `DEFAULT_MAX_CONCURRENT_QUERIES_PER_CONNECTION` equals `3`.
  - Expect:
    - The clone preserves the batch headline, status message, connection sections, and query rows.
    - The default concurrency constant is exactly `3`.
  - Mocks/fixtures:
    - Minimal connection section and query row fixtures.
  - Existing behavior to preserve:
    - None. This is a new contract test.

## Implementation Instructions

1. Add the shared batch view model and default concurrency constant to the shared batch module.
2. Add the new batch state field to `OpenReportState` so later tickets can update it while a report executes.
3. Keep the batch model backend/UI neutral. Do not add widget code or scheduler logic in this ticket.
4. Re-export the new batch model and constant from `src/query_execution/mod.rs`.
5. Add the unit test immediately so the container contract stays mechanically verifiable.

## Acceptance Criteria

- [x] The crate exposes a shared batch view model for the popup card.
- [x] The crate exposes a single default concurrency constant with value `3`.
- [x] Open reports can store the current batch view model while execution is running.
- [x] The batch view model test passes.

## Out of Scope

- Do not add the grouping helper yet.
- Do not add the label truncation helper yet.
- Do not change query scheduling or failure propagation yet.
- Do not add the popup UI yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted batch-contract tests:
   `cargo test query_execution::batch -- --nocapture`
   - Expect the command to exit successfully.

2. Run the open-report-state tests if any are added or updated by this ticket:
   `cargo test state::open_report_state -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
