# Ticket: Build the running query overlay card widget

Depends on: None

## Summary

Replace the imperative workspace fetch/progress card with a Blueprint-backed widget that renders the running-query overlay card. The widget should still present the current batch title, status message, connection rows, and query rows used while a report is fetching data, but the layout must come from a reusable Blueprint template instead of being assembled directly in Rust.

This ticket only covers the running/fetching state. It does not change the workspace overlay footer buttons, the error overlay, or the execution-state visibility rules.

## Current Behavior

The fetch/progress card shown while a report is running is currently built imperatively in `src/ui/workspace/query_execution_card.rs`.

That code:

- creates the outer card `Box`
- appends a title label and status label
- appends one vertical container for connection rows
- appends one vertical container for query rows
- builds each row widget directly in Rust

The current implementation works, but it is not Blueprint-backed, which means the running overlay card is still part of the legacy imperative GTK layout path.

## Desired Behavior

After this ticket:

- the running query overlay card must be a Blueprint-backed widget with a `Frame` root and card styling
- the public `build_query_execution_card(&QueryExecutionBatchViewModelV1) -> gtk::Widget` helper must keep the same signature
- the helper must instantiate the new widget and populate it from the supplied batch view model
- the widget must still render:
  - the batch headline/title text
  - the batch status message
  - one row per connection section
  - one row per query row
- the existing row content, icon names, and truncation behavior must remain unchanged
- the workspace overlay footer buttons and execution-state visibility rules must remain unchanged

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Add the new workspace-overlay Blueprint module to the exported Blueprint component list.

- `src/ui/blueprint/workspace_overlay/mod.rs`
  1. Create a new Blueprint overlay module for workspace overlay cards.
  2. Export the running-query overlay card widget from this module.

- `src/ui/blueprint/workspace_overlay/running_query_overlay_card/mod.rs`
  1. Create the Blueprint-backed running-query overlay card widget type.
  2. Move the card shell, title/status labels, and row host containers into the Blueprint template.
  3. Add methods that rebuild the connection and query row containers from a `QueryExecutionBatchViewModelV1`.

- `src/ui/blueprint/workspace_overlay/running_query_overlay_card/running_query_overlay_card.blp`
  1. Define the `Frame`-based card layout for the running query overlay.
  2. Provide template children for the title label, status label, connection rows box, and query rows box.

- `src/ui/workspace/query_execution_card.rs`
  1. Update `build_query_execution_card()` to instantiate the new Blueprint-backed widget instead of constructing the card shell imperatively.
  2. Keep the existing helper function signature and the row-rendering behavior unchanged.
  3. Update the module-local tests only where they need to point at the new widget implementation.

### Types, Classes, and Functions

#### Create

- `AkhRunningQueryOverlayCard` in `src/ui/blueprint/workspace_overlay/running_query_overlay_card/mod.rs`
  - Kind: widget wrapper
  - Signature: `pub(crate) struct AkhRunningQueryOverlayCard`
  - Visibility/export: exported from the workspace-overlay Blueprint module
  - Inputs: `QueryExecutionBatchViewModelV1`
  - Output/return value: a GTK card widget that renders the running-query overlay state
  - Behavior:
    - stores a Blueprint-backed card shell
    - rebuilds the connection rows and query rows from the supplied batch
    - preserves the existing title/status text and row ordering
  - Errors/exceptions:
    - Must not panic during normal batch rendering
  - Usage:
    - called by `build_query_execution_card()` in `src/ui/workspace/query_execution_card.rs`

#### Update

- `build_query_execution_card()` in `src/ui/workspace/query_execution_card.rs`
  - Kind: function
  - Current signature: `pub(crate) fn build_query_execution_card(batch: &QueryExecutionBatchViewModelV1) -> gtk::Widget`
  - New signature: unchanged
  - Required changes:
    1. Construct `AkhRunningQueryOverlayCard` from the supplied batch.
    2. Return the Blueprint-backed widget as `gtk::Widget`.
    3. Keep the current row-building content and tests aligned with the new widget.
  - Behavior to preserve:
    - label text, truncation, and status-icon behavior

### Tests

#### Update

- Test file: `src/ui/workspace/query_execution_card.rs`
  - Existing test name: the running-query card tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Keep the existing assertions for title, status, connection rows, query rows, and status icons.
    2. Update any test setup that depends on the old imperative card construction path.
    3. Add at least one assertion that the returned widget is still a card-style shell with the expected content tree.
  - Expect:
    - the tests still prove the same running overlay behavior after the Blueprint refactor

## Implementation Instructions

1. Add a new Blueprint workspace-overlay module under `src/ui/blueprint/workspace_overlay/`.
2. Create a Blueprint-backed card widget for the running query overlay.
3. Move the row-building shell into the new widget and keep the row content identical to the current behavior.
4. Update `build_query_execution_card()` to instantiate the new widget and return it as a `gtk::Widget`.
5. Keep the workspace overlay footer and execution-state logic unchanged in this ticket.
6. Run the verification commands below.

## Acceptance Criteria

- [x] The running query overlay card is created from a Blueprint template instead of being assembled imperatively in `src/ui/workspace/query_execution_card.rs`.
- [x] The running query overlay still renders the same title, status text, connection rows, and query rows.
- [x] The existing running-query card tests continue to pass after the refactor.

## Out of Scope

- Do not change the workspace overlay footer buttons.
- Do not change execution-state visibility logic.
- Do not change error-overlay rendering.
- Do not change report execution behavior.
- Do not add new query-row status icons.

# Verification

Run these checks after implementing this ticket:

1. Run the focused running-card tests:
   `cargo test query_execution_card --quiet`
   - Expect the command to exit successfully.

2. Run the full build:
   `cargo build --quiet`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
