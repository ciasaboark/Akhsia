# Ticket: Add the connection grouping helper

Depends on: `tickets/1c-add-batch-view-model-and-limit.md`

## Summary

Add the shared helper that groups ordered report queries by database connection for the multi-query execution flow. The helper must preserve the execution order that the scheduler already chose and only group together queries that share the same connection name.

The current codebase still has no reusable helper for converting an ordered query list into connection-local groups. Later backend and UI tickets need this grouping step to build per-connection batches and per-connection status lines.

## Current Behavior

The scheduler still produces a single ordered query list, and the execution code still consumes that list one query at a time. There is no shared helper that groups the ordered queries by connection while preserving the supplied order.

## Desired Behavior

After this ticket lands, the codebase must provide a deterministic helper that groups ordered report queries by connection name.

The helper must:

- accept the report's ordered `ReportQuery` slice and the scheduler's chosen execution order
- return one group per connection name
- preserve the supplied execution order inside each connection group
- preserve the order that connection names are first seen in the execution order
- not sort alphabetically

## Implementation Inventory

### Files to Change

- `src/query_execution/batch.rs`
  1. Create `QueryExecutionConnectionGroupV1`.
  2. Create `group_queries_by_connection`.
  3. Add a unit test that proves the grouping preserves execution order within each connection.

### Types, Classes, and Functions

#### Create

- `QueryExecutionConnectionGroupV1` in `src/query_execution/batch.rs`
  - Kind: struct
  - Signature: `pub(crate) struct QueryExecutionConnectionGroupV1 { ... }`
  - Visibility/export: crate-visible
  - Fields:
    - `connection_name: String`
    - `query_indices: Vec<usize>`
  - Behavior:
    - Represents one connection-local execution group in the same order the queries will run.

- `group_queries_by_connection` in `src/query_execution/batch.rs`
  - Kind: function
  - Signature: `pub(crate) fn group_queries_by_connection(queries: &[ReportQuery], execution_order: &[usize]) -> Vec<QueryExecutionConnectionGroupV1>`
  - Visibility/export: crate-visible
  - Inputs:
    - `queries`: the report's ordered queries
    - `execution_order`: the exact query index order chosen by the scheduler
  - Output/return value:
    - One group per connection name, in first-seen order, with query indices preserved in execution order
  - Behavior:
    - Preserve the supplied execution order within each connection group.
    - Create one group per unique connection name.
    - Keep queries that share a connection together.
    - Do not sort alphabetically.

### Tests

#### Create

- Test file: `src/query_execution/batch.rs`
  - Test name: `group_queries_by_connection_preserves_query_order_within_each_connection`
  - Test type: unit
  - Setup:
    - Create a small query list that uses at least two connections and an execution order that is not already grouped.
  - Action:
    - Call `group_queries_by_connection`.
  - Expect:
    - Queries that share a connection remain grouped together.
    - The query indices inside each group preserve the supplied execution order.
  - Mocks/fixtures:
    - Minimal `ReportQuery` fixtures with known connection names.
  - Existing behavior to preserve:
    - None. This is a new helper.

## Implementation Instructions

1. Add the grouping helper to the shared batch module.
2. Keep the helper backend/UI neutral.
3. Preserve the order supplied by the scheduler. Do not infer a different order in this ticket.
4. Add the focused unit test immediately so the order rules stay mechanically verifiable.

## Acceptance Criteria

- [x] Queries can be grouped by connection without reordering the scheduler's execution order.
- [x] The grouping helper preserves the first-seen connection order.
- [x] The grouping helper is deterministic.
- [x] The grouping helper test passes.

## Out of Scope

- Do not add the label truncation helper yet.
- Do not add the backend scheduler changes yet.
- Do not add the popup UI yet.
- Do not change query failure behavior yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted batch helper tests:
   `cargo test query_execution::batch -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
