# Ticket: Make the batch error overlay fully opaque

Depends on: `tickets/5a-shared-error-dialog-background-helper.md`, `tickets/5b-apply-error-dialog-background-to-manage-and-about-windows.md`, `tickets/5c-apply-error-dialog-background-to-sql-validation-popup.md`

## Summary

The batch execution overlay already switches to the error state when report execution fails, but the error overlay styling still allows report content to bleed through in some layouts. That makes the failure card harder to read and visually inconsistent with the plain error dialogs that use the shared opaque background helper.

This ticket tightens the batch error overlay styling so the error state has a solid opaque background and remains readable regardless of the report content behind it.

## Current Behavior

`WorkspaceHostComponent::refresh_view(...)` in `src/ui/workspace/mod.rs` toggles the `workspace-overlay-card-error` CSS class when the active overlay is in an error state. The existing CSS for that class uses the error palette, but the card can still appear translucent against the report viewport, letting report content show through behind the failure card.

## Desired Behavior

After this ticket lands:

- The batch error overlay must render with a solid opaque background.
- The overlay title, message text, action buttons, and layout must remain unchanged.
- The error styling must continue to use the existing error-state CSS class so the normal and error overlay code paths stay intact.

## Implementation Inventory

### Files to Change

- `src/ui/workspace/mod.rs`
  1. Update the `workspace-overlay-card-error` CSS rule so the error overlay background is fully opaque.
  2. Preserve the existing error border, shadow, and text styling.
  3. Leave the non-error overlay styling unchanged.

### Types, Classes, and Functions

#### Update

- `install_workspace_css(...)` in `src/ui/workspace/mod.rs`
  - Kind: function
  - Current signature: `fn install_workspace_css(display: &gtk::gdk::Display)`
  - New signature: unchanged
  - Required changes:
    1. Adjust the `workspace-overlay-card-error` CSS rule so the background is opaque.
    2. Preserve the existing selector shape and all non-background error-state styling.
    3. Keep the normal `workspace-overlay-card` rule unchanged.

- `WorkspaceHostComponent::refresh_view(...)` in `src/ui/workspace/mod.rs`
  - Kind: method
  - Current signature: `fn refresh_view(&mut self)`
  - New signature: unchanged
  - Required changes:
    1. Leave the error-class toggling logic unchanged.
    2. Do not change when the overlay enters or leaves the error state.
    3. Continue using the existing `workspace-overlay-card-error` class for the failure card.

### Tests

None. This ticket only changes styling. Verification is covered by the manual UI steps in `# Verification`.

## Implementation Instructions

1. Update the error-state workspace overlay CSS so the failure card background is fully opaque.
2. Do not change the overlay text, buttons, or error-state toggling logic.
3. Keep the existing non-error overlay styling intact.

## Acceptance Criteria

- [x] The batch error overlay no longer shows report content through the card background.
- [x] The overlay title, message, and buttons remain unchanged.

## Out of Scope

- Do not change the plain error dialogs in this ticket.
- Do not change the query-list or SQL validation popups in this ticket.
- Do not change the manage-connections or About-window dialogs in this ticket.
- Do not redesign the overlay layout.
- Do not change the wording of any error message.
- Do not change the overlay action buttons.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted app tests:
   `cargo test app::tests -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

3. Perform a manual UI check:
   - Start the app with `cargo run --bin akhsia`.
   - Trigger a batch execution failure that shows the `Error Fetching Data` overlay.
   - Confirm the error overlay card is fully opaque and does not show report content bleeding through.
   - Confirm the overlay still shows the same title, message, and action buttons.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
