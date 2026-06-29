# Ticket: Build the error overlay card widget

Depends on: None

## Summary

Replace the workspace execution-failure card with a Blueprint-backed widget that renders the error overlay content. The widget should preserve the existing error headline and message behavior used when report execution fails, but the shell layout must come from a reusable Blueprint template instead of a hand-built GTK subtree.

This ticket only covers the failure/error state. Do not change the running-query card, the overlay footer buttons, or the execution-state visibility rules in this ticket.

## Current Behavior

When the active report enters `ExecutionState::Failed`, the workspace shell currently reuses the same overlay shell and applies error styling while showing failure text in the progress row. The error presentation is still assembled through imperative GTK code in `src/ui/workspace/mod.rs`.

That means the failure state is not yet a Blueprint-backed widget even though the rest of the overlay shell already uses reusable GTK containers.

## Desired Behavior

After this ticket:

- the failure/error overlay content must be a Blueprint-backed widget with a `Frame` root and card styling
- the widget must still render the current error headline and failure message used by the workspace overlay
- the shell must continue to decide when the failure state is visible and which footer actions are shown
- the widget must not change the existing `ExecutionState::Failed` visibility rules or report-execution semantics

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Add the new workspace-overlay Blueprint module to the exported Blueprint component list.

- `src/ui/blueprint/workspace_overlay/mod.rs`
  1. Export the error-overlay widget from the new workspace-overlay module.

- `src/ui/blueprint/workspace_overlay/error_overlay_card/mod.rs`
  1. Create the Blueprint-backed error overlay card widget type.
  2. Move the failure headline, failure message, and card shell into the Blueprint template.
  3. Add methods that update the widget from the current execution failure state.

- `src/ui/blueprint/workspace_overlay/error_overlay_card/error_overlay_card.blp`
  1. Define the `Frame`-based card layout for the error overlay.
  2. Provide template children for the headline label, failure message label, and any supporting text rows needed by the layout.

- `src/ui/workspace/mod.rs`
  1. Update the failure-state overlay content path to instantiate the new Blueprint-backed error card widget.
  2. Keep the overlay footer button visibility rules unchanged.
  3. Keep the `ExecutionState::Failed` visibility and CSS-class behavior unchanged.

### Types, Classes, and Functions

#### Create

- `AkhErrorOverlayCard` in `src/ui/blueprint/workspace_overlay/error_overlay_card/mod.rs`
  - Kind: widget wrapper
  - Signature: `pub(crate) struct AkhErrorOverlayCard`
  - Visibility/export: exported from the workspace-overlay Blueprint module
  - Inputs: the failure headline and message derived from `ExecutionState::Failed`
  - Output/return value: a GTK card widget that renders the error overlay state
  - Behavior:
    - stores a Blueprint-backed card shell
    - renders the current failure headline and message
    - preserves existing wrapping and selectable-text behavior
  - Errors/exceptions:
    - Must not panic during normal failure-state rendering
  - Usage:
    - called by the workspace overlay rendering path in `src/ui/workspace/mod.rs`

#### Update

- `build_active_overlay_progress_content()` in `src/ui/workspace/mod.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Return the new Blueprint-backed error card widget when the active report is in `ExecutionState::Failed`.
    2. Preserve the existing running-state batch card and spinner fallback behavior.
    3. Keep the same error text content that currently appears in the overlay.
  - Behavior to preserve:
    - the overlay still appears only for running and failed states
    - the overlay footer buttons remain controlled by the existing action-state helpers

### Tests

#### Update

- Test file: `src/ui/workspace/mod.rs`
  - Existing test name: the workspace overlay state tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Add or update assertions so the failed execution state renders the new error card widget.
    2. Keep the existing assertions for overlay visibility, footer actions, and cancel/retry button states.
    3. Preserve the running-state assertions already covered by the module.
  - Expect:
    - the tests still prove that failed executions render the expected overlay content after the Blueprint refactor

## Implementation Instructions

1. Add a new Blueprint workspace-overlay module under `src/ui/blueprint/workspace_overlay/`.
2. Create a Blueprint-backed card widget for the error overlay content.
3. Update the workspace overlay rendering path so failed executions instantiate the new widget.
4. Keep the running-state logic and footer-action visibility rules unchanged in this ticket.
5. Run the verification commands below.

## Acceptance Criteria

- [x] The failure overlay content is created from a Blueprint template instead of being assembled imperatively in `src/ui/workspace/mod.rs`.
- [x] The failure overlay still renders the same headline and message for `ExecutionState::Failed`.
- [x] The workspace overlay tests continue to pass after the refactor.

## Out of Scope

- Do not change the running-query overlay card.
- Do not change the workspace overlay footer buttons.
- Do not change execution-state visibility rules.
- Do not change report execution logic.
- Do not change the overlay CSS classes.

# Verification

Run these checks after implementing this ticket:

1. Run the focused workspace-overlay tests:
   `cargo test workspace --quiet`
   - Expect the command to exit successfully.

2. Run the full build:
   `cargo build --quiet`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
