# Ticket: Add the query row contract

Depends on: None

## Summary

Add the shared contract for one query row in the multi-query execution popup. This ticket only defines the per-query row contract and the status enum that later UI code will map to the spinner, green check, or red x icons.

The current codebase still has no reusable query-row contract for the batch popup. Later tickets will use this contract when they assemble the full batch view model and render the row list.

## Current Behavior

The execution overlay still renders from a single headline/detail state and does not have a shared type for one query row. There is no reusable query-row contract for later backend or UI code to import.

## Desired Behavior

After this ticket lands, the codebase must provide a shared query-row contract that can represent one row in the batch execution card.

The query-row contract must:

- store the connection name that owns the row
- store the query name shown in the popup
- store the row status needed by later UI rendering
- be cloneable and debuggable so it can move between the app state and the popup widget builder

## Implementation Inventory

### Files to Change

- `src/query_execution/batch.rs`
  1. Create `QueryExecutionQueryRowV1`.
  2. Create `QueryExecutionQueryStatusV1`.
  3. Add a unit test that constructs and clones one query row.

- `src/query_execution/mod.rs`
  1. Re-export the new query row contract so later tickets can import it from `crate::query_execution`.

### Types, Classes, and Functions

#### Create

- `QueryExecutionQueryRowV1` in `src/query_execution/batch.rs`
  - Kind: struct
  - Signature: `pub(crate) struct QueryExecutionQueryRowV1 { ... }`
  - Visibility/export: crate-visible
  - Fields:
    - `connection_name: String`
    - `query_name: String`
    - `status: QueryExecutionQueryStatusV1`
  - Behavior:
    - Represents one query row in the multi-query execution popup.
    - Must be cloneable and debuggable.

- `QueryExecutionQueryStatusV1` in `src/query_execution/batch.rs`
  - Kind: enum
  - Signature: `pub(crate) enum QueryExecutionQueryStatusV1 { ... }`
  - Visibility/export: crate-visible
  - Variants:
    - `Queued`
    - `Running`
    - `Succeeded`
    - `Failed { non_recoverable: bool }`
    - `Skipped`
  - Behavior:
    - Describes the row icon state and any later failure-scope metadata needed by the backend.

### Tests

#### Create

- Test file: `src/query_execution/batch.rs`
  - Test name: `query_row_contract_clones_cleanly`
  - Test type: unit
  - Setup:
    - Construct one `QueryExecutionQueryRowV1` using one of the `QueryExecutionQueryStatusV1` variants.
  - Action:
    - Clone the row and compare the copied fields.
  - Expect:
    - The clone preserves the connection name, query name, and query status value.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - None. This is a new contract test.

## Implementation Instructions

1. Add the query row contract to the shared batch module.
2. Keep the type backend/UI neutral. Do not add GTK types or backend scheduler code here.
3. Re-export the new query row contract from `src/query_execution/mod.rs`.
4. Add the small unit test immediately so the contract stays mechanically verifiable.

## Acceptance Criteria

- [x] The crate exposes a shared query-row contract for batch execution rows.
- [x] The query row contract includes the connection name, query name, and row status.
- [x] The contract is cloneable and debuggable.
- [x] The query row contract test passes.

## Out of Scope

- Do not add the batch view model yet.
- Do not add the label truncation helper yet.
- Do not add the popup UI yet.
- Do not change query scheduling or failure propagation yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted batch-contract tests:
   `cargo test query_execution::batch -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
