# Ticket: Add the batch failure policy contract

Depends on: `tickets/1c-add-batch-view-model-and-limit.md`

## Summary

Add the shared failure-policy contract that lets the backend tell the app whether one query failure should fail only the current query or the rest of the current batch. This ticket also adds the ODBC classification helper and the private ODBC failure wrapper used to carry both the failure message and the policy.

The current codebase still reports failures without a shared batch-scope policy. Later backend and app tickets need a concrete failure-policy enum so they can keep one connection batch isolated from the rest of the report execution.

## Current Behavior

`ReportExecutionUpdate::Failed` still carries only a host and message. The app cannot distinguish between a query-local failure and a batch-fatal failure. The ODBC layer also does not expose a shared helper that turns driver diagnostics into a batch failure policy, and it does not yet return a structured failure wrapper containing that policy.

## Desired Behavior

After this ticket lands:

- the shared execution update contract must carry an explicit batch failure policy
- the policy must fail closed when the driver cannot prove a query-only failure
- the ODBC helper must classify ambiguous or missing severity as batch-fatal

## Implementation Inventory

### Files to Change

- `src/query_execution/mod.rs`
  1. Add `QueryExecutionFailurePolicyV1`.
  2. Extend `ReportExecutionUpdate::Failed` with a `failure_policy` field.
  3. Re-export the new policy so later backend and app code can import it from `crate::query_execution`.

- `src/query_execution/odbc.rs`
  1. Add `classify_odbc_failure_policy`.
  2. Make the helper fail closed to `FailBatch` when severity is unavailable or unclear.
  3. Add the private `OdbcExecutionFailureV1` wrapper used to carry the message and policy together.
  4. Add targeted unit tests for the classification helper.

### Types, Classes, and Functions

#### Create

- `QueryExecutionFailurePolicyV1` in `src/query_execution/mod.rs`
  - Kind: enum
  - Signature: `pub(crate) enum QueryExecutionFailurePolicyV1 { ... }`
  - Visibility/export: crate-visible
  - Variants:
    - `FailBatch`
    - `FailOnlyThisQuery`
  - Behavior:
    - Describes whether later queued queries in the current batch must also fail.

- `classify_odbc_failure_policy` in `src/query_execution/odbc.rs`
  - Kind: function
  - Signature: `pub(crate) fn classify_odbc_failure_policy(...) -> QueryExecutionFailurePolicyV1`
  - Visibility/export: crate-visible
  - Inputs:
    - The ODBC diagnostic or error information available from the driver.
  - Output/return value:
    - `FailOnlyThisQuery` only when the helper can prove the error was query-local.
    - `FailBatch` when the severity is missing, unclear, or connection-level.
  - Behavior:
    - Fail closed when the driver cannot classify the error precisely.

- `OdbcExecutionFailureV1` in `src/query_execution/odbc.rs`
  - Kind: struct
  - Signature: `struct OdbcExecutionFailureV1 { ... }`
  - Visibility/export: private to the module
  - Fields:
    - `message: String`
    - `failure_policy: QueryExecutionFailurePolicyV1`
  - Behavior:
    - Carries an ODBC failure message together with the policy needed by later batch-failure propagation.

#### Update

- `ReportExecutionUpdate::Failed` in `src/query_execution/mod.rs`
  - Kind: enum variant
  - Current signature: `Failed { host: String, message: String }`
  - New signature: `Failed { host: String, message: String, failure_policy: QueryExecutionFailurePolicyV1 }`
  - Required changes:
    1. Add `failure_policy`.
    2. Keep the existing host and message text unchanged.
    3. Preserve the existing `QueryCancelled` and success update variants unchanged.
  - Behavior to preserve:
    - The worker still reports the same host and human-readable failure message.

### Tests

#### Create

- Test file: `src/query_execution/odbc.rs`
  - Test name: `classify_odbc_failure_policy_fails_closed_when_severity_is_unknown`
  - Test type: unit
  - Setup:
    - Build or stub one driver error case that does not expose clear connection-level severity.
  - Action:
    - Call `classify_odbc_failure_policy`.
  - Expect:
    - The helper returns `QueryExecutionFailurePolicyV1::FailBatch`.
  - Mocks/fixtures:
    - A minimal ODBC diagnostic fixture or a deterministic test double.
  - Existing behavior to preserve:
    - Existing ODBC success and row streaming behavior stays intact.

- Test file: `src/query_execution/odbc.rs`
  - Test name: `classify_odbc_failure_policy_treats_syntax_errors_as_query_local`
  - Test type: unit
  - Setup:
    - Build or stub one driver error case with a query syntax SQLSTATE such as `42000`.
  - Action:
    - Call `classify_odbc_failure_policy`.
  - Expect:
    - The helper returns `QueryExecutionFailurePolicyV1::FailOnlyThisQuery`.
  - Mocks/fixtures:
    - A minimal ODBC diagnostic fixture or a deterministic test double.
  - Existing behavior to preserve:
    - Existing ODBC success and row streaming behavior stays intact.

## Implementation Instructions

1. Add the batch failure-policy enum to the shared query-execution contract.
2. Extend the failure update payload so the app can tell whether the failure is batch-fatal.
3. Add the ODBC classification helper and fail closed when severity is unclear.
4. Keep the helper deterministic and keep the existing error text unchanged.

## Acceptance Criteria

- [x] Failure updates carry an explicit batch failure policy.
- [x] Unknown ODBC failure severity defaults to `FailBatch`.
- [x] The policy enum is shared across the backend and app layers.
- [x] The ODBC policy-classification test passes.

## Out of Scope

- Do not change SQLite failure handling yet.
- Do not change the app failure propagation yet.
- Do not change the popup UI yet.
- Do not add a user-facing setting for failure policy yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted ODBC tests:
   `cargo test query_execution::odbc -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
