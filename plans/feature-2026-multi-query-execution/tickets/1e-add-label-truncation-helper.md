# Ticket: Add the batch label truncation helper

Depends on: `tickets/1d-add-connection-grouping-helper.md`

## Summary

Add the shared helper that formats one popup row label from a connection name and query name while preserving readability as long as possible. The helper must implement the truncation rule from the plan:

- truncate the connection name first
- stop truncating the connection name once it would drop below 10 characters
- then truncate the query name down to 10 characters
- after both names are at 10 characters, alternate one character at a time between connection and query until the label fits

The helper must be deterministic and character-count based so later UI code can render the same label every time.

## Current Behavior

There is no shared label-formatting helper for the batch popup. Later UI code would have to duplicate the truncation rule if this ticket does not add a shared helper first.

## Desired Behavior

After this ticket lands, the codebase must provide:

- one shared batch label type that carries the original connection name, original query name, and the final display text
- one helper that applies the alternating truncation rule using character counts, not pixel measurement
- one deterministic output string that the UI can render in the batch popup

The helper must preserve both names as much as possible and use `...` whenever a side is truncated.

## Implementation Inventory

### Files to Change

- `src/query_execution/batch.rs`
  1. Create `QueryExecutionBatchLabelV1`.
  2. Create `truncate_connection_and_query_label`.
  3. Add a unit test that proves the connection name is truncated before the query name and the alternating rule is respected.

### Types, Classes, and Functions

#### Create

- `QueryExecutionBatchLabelV1` in `src/query_execution/batch.rs`
  - Kind: struct
  - Signature: `pub(crate) struct QueryExecutionBatchLabelV1 { ... }`
  - Visibility/export: crate-visible
  - Fields:
    - `connection_name: String`
    - `query_name: String`
    - `display_text: String`
  - Behavior:
    - Carries the fully formatted row label that the UI will render.

- `truncate_connection_and_query_label` in `src/query_execution/batch.rs`
  - Kind: function
  - Signature: `pub(crate) fn truncate_connection_and_query_label(connection_name: &str, query_name: &str, available_character_budget: usize) -> QueryExecutionBatchLabelV1`
  - Visibility/export: crate-visible
  - Inputs:
    - `connection_name`: database connection label
    - `query_name`: query title
    - `available_character_budget`: total character budget available before the status icon starts to collide with the text
  - Output/return value:
    - A `QueryExecutionBatchLabelV1` containing the original names and the formatted display text
  - Behavior:
    - Use the alternating truncation rule from the summary.
    - Never truncate either side below 10 characters until both sides are at 10 characters.
    - Once both sides are at 10 characters, reduce one character at a time from alternating sides.
    - Use `...` when a side is truncated.
    - Preserve both names in the final display text when the budget allows.

### Tests

#### Create

- Test file: `src/query_execution/batch.rs`
  - Test name: `truncate_connection_and_query_label_follows_connection_first_rule`
  - Test type: unit
  - Setup:
    - Use one long connection name and one long query name plus a small character budget.
  - Action:
    - Call `truncate_connection_and_query_label`.
  - Expect:
    - The connection name is reduced before the query name.
    - Neither side drops below 10 characters until both sides are at 10.
    - The final display text contains the ellipsis marker.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - None. This is a new helper.

## Implementation Instructions

1. Add the batch label helper to the shared batch module.
2. Make the truncation behavior deterministic by counting characters, not display pixels.
3. Keep the helper backend/UI neutral.
4. Add the focused unit test immediately so the truncation rule stays mechanically verifiable.

## Acceptance Criteria

- [ ] The batch-label helper truncates the connection name first.
- [ ] The batch-label helper never truncates either side below 10 characters until both sides are at 10.
- [ ] The batch-label helper alternates truncation between connection and query after both sides reach 10 characters.
- [ ] The helper is deterministic and character-count based.
- [ ] The label helper test passes.

## Out of Scope

- Do not add the popup UI yet.
- Do not add the scheduler yet.
- Do not add the failure policy yet.
- Do not change query scheduling order in this ticket.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted batch helper tests:
   `cargo test query_execution::batch -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
