# Ticket: Build the batch card shell

Depends on: `tickets/1a-add-connection-section-contract.md`, `tickets/1c-add-batch-view-model-and-limit.md`

## Summary

Create the GTK widget builder that renders the batch execution card shell. This ticket is responsible for the card title, the per-connection status lines, and the container that later tickets will fill with query rows.

The current workspace overlay still renders a single headline/detail progress area. There is no dedicated widget builder for the batch execution card shell yet.

## Current Behavior

`src/ui/workspace/mod.rs` still builds a centered overlay with a single progress row and spinner. There is no dedicated batch card widget builder and no reusable helper for rendering the per-connection lines.

## Desired Behavior

After this ticket lands, the UI code must be able to build a batch card that shows:

- the title `Fetching Data`
- one status line per connection section
- a card container that later tickets can populate with per-query rows

This ticket only covers the card shell and the connection rows. It must not add the query-row status icons yet.

## Implementation Inventory

### Files to Change

- `src/ui/workspace/mod.rs`
  1. Declare the new `query_execution_card` module.
  2. Import the batch view model and connection section types needed by the card builder.
  3. Keep the existing overlay behavior unchanged for now.

- `src/ui/workspace/query_execution_card.rs`
  1. Create `build_query_execution_card`.
  2. Create `build_query_execution_connection_row`.
  3. Add tests that prove the card title and connection rows render from the batch view model.

### Types, Classes, and Functions

#### Create

- `build_query_execution_card` in `src/ui/workspace/query_execution_card.rs`
  - Kind: function
  - Signature: `pub(crate) fn build_query_execution_card(batch: &QueryExecutionBatchViewModelV1) -> gtk::Widget`
  - Visibility/export: crate-visible
  - Inputs:
    - `batch`: the current batch execution view model
  - Output/return value:
    - A GTK widget containing the batch execution card shell
  - Behavior:
    - Render the title `Fetching Data`.
    - Render the batch status message.
    - Render one connection row for each connection section in the batch view model.
    - Leave query rows to later tickets.

- `build_query_execution_connection_row` in `src/ui/workspace/query_execution_card.rs`
  - Kind: function
  - Signature: `fn build_query_execution_connection_row(section: &QueryExecutionConnectionSectionV1) -> gtk::Widget`
  - Visibility/export: private to the module
  - Behavior:
    - Render one connection status line in the form `"<connection name>: <status text>"`.

### Tests

#### Create

- Test file: `src/ui/workspace/query_execution_card.rs`
  - Test name: `build_query_execution_card_renders_the_title_and_connection_rows`
  - Test type: unit
  - Setup:
    - Build a sample batch view model with at least two connection sections.
  - Action:
    - Call `build_query_execution_card`.
  - Expect:
    - The rendered widget tree contains the `Fetching Data` title.
    - The rendered widget tree contains one row per connection section.
  - Mocks/fixtures:
    - Minimal batch view model fixtures.
  - Existing behavior to preserve:
    - None. This is new UI behavior.

## Implementation Instructions

1. Create the dedicated batch-card widget builder module.
2. Render only the shell and the connection rows in this ticket.
3. Keep the workspace overlay placement and footer buttons unchanged for now.
4. Use the shared batch view model and connection section types from the earlier tickets.

## Acceptance Criteria

- [x] The batch card shows the title `Fetching Data`.
- [x] The batch card shows one connection line per connection section.
- [x] The card shell test passes.

## Out of Scope

- Do not add query rows yet.
- Do not add row icons yet.
- Do not wire the workspace overlay to the batch card yet.
- Do not change the existing overlay footer or positioning yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted UI widget tests:
   `cargo test ui::workspace::query_execution_card -- --nocapture`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
