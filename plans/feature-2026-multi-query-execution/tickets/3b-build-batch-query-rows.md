# Ticket: Build the batch query rows

Depends on: `tickets/1b-add-query-row-contract.md`, `tickets/1e-add-label-truncation-helper.md`, `tickets/3a-build-batch-card-shell.md`

## Summary

Add the per-query row builder and row icon mapping for the batch execution card. This ticket is responsible for the query name label, the connection/query truncation helper usage, and the spinner/check/x icon selection for each row.

The current batch card shell still cannot render per-query status rows. There is no shared query-row widget builder that applies the truncation helper or maps row status to an icon.

## Current Behavior

`src/ui/workspace/query_execution_card.rs` does not yet render one row per query. The UI still has to rely on the old single-line execution overlay and cannot show query-specific status icons in the batch card.

## Desired Behavior

After this ticket lands, the batch card must render one row per query with:

- the connection name and query name combined into one readable label
- the label truncated by the shared helper before it collides with the status icon
- a spinner while the row is queued or running
- a green checkmark icon after success
- a red x icon after failure

The row builder must use the shared label truncation helper instead of re-implementing the truncation rule.

## Implementation Inventory

### Files to Change

- `src/ui/workspace/query_execution_card.rs`
  1. Add `build_query_execution_query_row`.
  2. Add the row-status-to-icon mapping inside the card builder.
  3. Add tests that prove the row builder uses the expected status icon and truncation rule.

### Types, Classes, and Functions

#### Create

- `build_query_execution_query_row` in `src/ui/workspace/query_execution_card.rs`
  - Kind: function
  - Signature: `fn build_query_execution_query_row(row: &QueryExecutionQueryRowV1, available_character_budget: usize) -> gtk::Widget`
  - Visibility/export: private to the module
  - Behavior:
    - Render one query row with the truncated connection/query label.
    - Use the shared label helper from ticket 1e.
    - Render the correct status icon for the row state.

#### Update

- `build_query_execution_card` in `src/ui/workspace/query_execution_card.rs`
  - Kind: function
  - Current signature: `pub(crate) fn build_query_execution_card(batch: &QueryExecutionBatchViewModelV1) -> gtk::Widget`
  - New signature: unchanged
  - Required changes:
    1. Render one query row per query in the batch view model.
    2. Choose the spinner/check/x icon from the row status.
    3. Keep the title and connection rows from ticket 3a unchanged.
  - Behavior to preserve:
    - The title and connection rows continue to render exactly as ticket 3a defined them.

### Tests

#### Create

- Test file: `src/ui/workspace/query_execution_card.rs`
  - Test name: `build_query_execution_query_row_truncates_labels_before_the_status_icon`
  - Test type: unit
  - Setup:
    - Build one long connection name and one long query name with a small available character budget.
  - Action:
    - Call `build_query_execution_query_row`.
  - Expect:
    - The rendered label uses the shared truncation helper.
    - The connection name is truncated before the query name.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The status icon remains visible after truncation.

- Test file: `src/ui/workspace/query_execution_card.rs`
  - Test name: `build_query_execution_query_row_uses_the_expected_status_icons`
  - Test type: unit
  - Setup:
    - Build a sample batch view model containing queued, running, succeeded, and failed rows.
  - Action:
    - Call `build_query_execution_query_row` for each status variant.
  - Expect:
    - Queued and running rows show the spinner.
    - Succeeded rows show the green check icon.
    - Failed rows show the red x icon.
  - Mocks/fixtures:
    - Minimal batch row fixtures.
  - Existing behavior to preserve:
    - The title and connection lines remain visible.

## Implementation Instructions

1. Add the per-query row widget builder to the batch-card module.
2. Use the shared truncation helper from ticket 1e; do not duplicate the truncation rule.
3. Map each row status to the requested spinner/check/x icon.
4. Keep the shell and connection-line behavior from ticket 3a unchanged.

## Acceptance Criteria

- [ ] The batch card shows one query row per query.
- [ ] Query labels are truncated before they collide with the status icon.
- [ ] Queued and running rows show a spinner.
- [ ] Successful rows show a green checkmark icon.
- [ ] Failed rows show a red x icon.
- [ ] The row icon tests pass.

## Out of Scope

- Do not wire the workspace overlay to the batch card yet.
- Do not change the backend execution scheduler yet.
- Do not change failure policy behavior yet.
- Do not add thumbnail caching or other unrelated UI work.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted UI widget tests:
   `cargo test ui::workspace::query_execution_card -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
