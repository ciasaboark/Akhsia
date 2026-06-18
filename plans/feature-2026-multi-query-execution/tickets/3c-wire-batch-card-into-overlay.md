# Ticket: Wire the batch card into the workspace overlay

Depends on: `tickets/2d-apply-batch-failure-policy.md`, `tickets/3a-build-batch-card-shell.md`, `tickets/3b-build-batch-query-rows.md`

## Summary

Replace the single-query execution overlay content in the workspace host with the new batch card widget. This ticket keeps the existing overlay positioning, footer buttons, and error-card styling, but swaps the inner progress content to the shared batch view model.

The current workspace overlay still renders a single progress row and spinner from `ExecutionState`. It does not yet read the batch view model stored on the open report.

## Current Behavior

`src/ui/workspace/mod.rs` still renders a centered execution overlay that only knows how to show a single headline, a single detail line, and a spinner or failure card. It cannot render the batch card or show the per-query row list.

## Desired Behavior

After this ticket lands, the workspace overlay must:

- render the batch card when the active report has a batch view model
- keep the overlay centered and sized like the current execution card
- keep the existing error-card styling, footer buttons, and cancel/retry behavior
- stop relying on the single headline/detail progress row for the visible popup content

The batch card should come from `OpenReportState.query_execution_batch_state`.

## Implementation Inventory

### Files to Change

- `src/ui/workspace/mod.rs`
  1. Replace the single progress-row content with the batch card widget.
  2. Update the overlay helper functions so the visible status text comes from the batch view model instead of the old single detail string.
  3. Remove the standalone overlay spinner from the progress row; the batch card rows own the loading indicator instead.

- `src/ui/workspace/query_execution_card.rs`
  1. Expose the batch card builder so the workspace overlay can embed it.
  2. Keep the card shell and query-row builders unchanged from the earlier tickets.

### Types, Classes, and Functions

#### Update

- `WorkspaceHostComponent::init` in `src/ui/workspace/mod.rs`
  - Kind: method
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Install the batch card widget into the existing overlay container.
    2. Keep the overlay centered and sized like the current execution card.
    3. Keep the footer action buttons attached to the same overlay container.
  - Behavior to preserve:
    - Existing overlay placement and button wiring.

- `refresh_view` in `src/ui/workspace/mod.rs`
  - Kind: method
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Render the batch card when the active report execution state is running or failed.
    2. Keep the existing overlay visibility rules intact.
    3. Stop assuming there is only one detail line.
  - Behavior to preserve:
    - Existing report-view refresh behavior outside the execution overlay.

- `overlay_headline`, `overlay_detail`, `active_overlay_shows_spinner`, and related helper functions in `src/ui/workspace/mod.rs`
  - Kind: functions
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Continue to drive the title, status, and spinner visibility from the execution state and batch state together.
    2. Stop assuming there is only one detail line.
    3. Keep the error-card styling decision in the existing helper.
  - Behavior to preserve:
    - The existing Cancel / Retry / Edit action-button visibility rules.

### Tests

#### Create

- Test file: `src/ui/workspace/mod.rs`
  - Test name: `refresh_view_renders_the_batch_card_when_batch_state_is_present`
  - Test type: unit
  - Setup:
    - Build one open report with a populated batch view model.
  - Action:
    - Call `refresh_view`.
  - Expect:
    - The overlay uses the batch card widget instead of the old single progress row.
    - The footer button visibility still follows the execution state.
  - Mocks/fixtures:
    - Minimal open-report fixtures.
  - Existing behavior to preserve:
    - The overlay remains centered and the error styling still applies on failure.

## Implementation Instructions

1. Replace the visible progress content with the batch card widget created by the earlier tickets.
2. Keep the overlay container, positioning, and footer buttons unchanged.
3. Keep the existing error-card styling and action-button visibility rules.
4. Update only the helper logic needed to read the batch view model and render it.

## Acceptance Criteria

- [ ] The execution popup renders the batch card from `OpenReportState.query_execution_batch_state`.
- [ ] The popup keeps the same centered overlay placement and footer buttons.
- [ ] The popup still uses the error-card styling for failures.
- [ ] The overlay integration test passes.

## Out of Scope

- Do not change the backend scheduler in this ticket.
- Do not change failure classification in this ticket.
- Do not change the shared batch model types in this ticket except for the fields they already expose.
- Do not add thumbnail caching or unrelated workspace work.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted workspace tests:
   `cargo test ui::workspace:: -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
