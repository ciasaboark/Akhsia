# Ticket: Add the connection section contract

Depends on: None

## Summary

Add the shared contract for one connection status section in the multi-query execution popup. This ticket only defines the connection-side batch contract: the label text shown for one connection and the connection gate status shown beside it.

The current codebase still has no shared type that can describe one connection line in the new batch execution card. Later tickets will use this contract when they build the batch view model and the UI.

## Current Behavior

The execution overlay still renders from a single headline/detail state and does not have a shared type for one connection line. There is no reusable connection section contract for later backend or UI code to import.

## Desired Behavior

After this ticket lands, the codebase must provide a shared connection section contract that can represent one connection line in the batch execution card.

The connection section contract must:

- store the connection name shown in the popup
- store the short status text shown next to the connection name
- store the connection gate state needed by later UI rendering
- be cloneable and debuggable so it can move between the app state and the popup widget builder

## Implementation Inventory

### Files to Change

- `src/query_execution/batch.rs`
  1. Create `QueryExecutionConnectionSectionV1`.
  2. Create `QueryExecutionConnectionStatusV1`.
  3. Add a unit test that constructs and clones one connection section.

- `src/query_execution/mod.rs`
  1. Declare the new `batch` submodule.
  2. Re-export the new connection section contract so later tickets can import it from `crate::query_execution`.

### Types, Classes, and Functions

#### Create

- `QueryExecutionConnectionSectionV1` in `src/query_execution/batch.rs`
  - Kind: struct
  - Signature: `pub(crate) struct QueryExecutionConnectionSectionV1 { ... }`
  - Visibility/export: crate-visible
  - Fields:
    - `connection_name: String`
    - `status_text: String`
    - `status: QueryExecutionConnectionStatusV1`
  - Behavior:
    - Represents one connection status line in the multi-query execution popup.
    - Must be cloneable and debuggable.

- `QueryExecutionConnectionStatusV1` in `src/query_execution/batch.rs`
  - Kind: enum
  - Signature: `pub(crate) enum QueryExecutionConnectionStatusV1 { ... }`
  - Visibility/export: crate-visible
  - Variants:
    - `Closed`
    - `Opening`
    - `Open`
    - `Failed { message: String }`
  - Behavior:
    - Describes whether the connection gate is closed, opening, open, or failed.

### Tests

#### Create

- Test file: `src/query_execution/batch.rs`
  - Test name: `connection_section_contract_clones_cleanly`
  - Test type: unit
  - Setup:
    - Construct one `QueryExecutionConnectionSectionV1` using one of the `QueryExecutionConnectionStatusV1` variants.
  - Action:
    - Clone the section and compare the copied fields.
  - Expect:
    - The clone preserves the connection name, status text, and connection status value.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - None. This is a new contract test.

## Implementation Instructions

1. Add the connection section contract to the shared batch module.
2. Keep the type backend/UI neutral. Do not add GTK types or backend scheduler code here.
3. Re-export the new connection section contract from `src/query_execution/mod.rs`.
4. Add the small unit test immediately so the contract stays mechanically verifiable.

## Acceptance Criteria

- [x] The crate exposes a shared connection section contract for batch execution status lines.
- [x] The connection section contract includes the connection name, short status text, and gate status.
- [x] The contract is cloneable and debuggable.
- [x] The connection section contract test passes.

## Out of Scope

- Do not add query-row contracts yet.
- Do not add the batch view model yet.
- Do not add the label truncation helper yet.
- Do not change query scheduling or failure propagation yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted batch-contract tests:
   `cargo test query_execution::batch -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
