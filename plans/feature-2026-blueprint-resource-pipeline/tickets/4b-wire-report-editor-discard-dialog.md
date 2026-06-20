# Ticket: Wire the report editor discard prompt to AkhDiscardDialog

Depends on: `tickets/4a-create-akh-discard-dialog.md`

## Summary

Update the report-editor close-warning flow in `src/ui/new_report_dialog.rs` so it uses the reusable `AkhDiscardDialog` widget created by the previous ticket. This ticket should keep the existing close-guard behavior in the report editor and only replace the discard prompt shell.

## Current Behavior

`show_discard_report_changes_dialog(...)` in `src/ui/new_report_dialog.rs` still builds its own GTK warning window manually.

The helper exists solely to ask whether the user wants to discard unsaved report edits before closing the report editor.

## Desired Behavior

Refactor the report-editor discard prompt so it opens `AkhDiscardDialog` instead of building a standalone warning window.

Required behavior:

- The dialog title must remain `Discard Changes`.
- The main message must remain the existing discard warning text.
- The dialog must still show only `Cancel` and `Discard Changes` actions.
- Clicking `Cancel` must close only the discard prompt.
- Clicking `Discard Changes` must set the existing close guard to allow closing, then close both the discard prompt and the report editor dialog.
- Escape-key close behavior should continue to dismiss the prompt.

Do not move the close-guard logic out of `new_report_dialog.rs`.

## Implementation Inventory

### Files to Change

- `src/ui/new_report_dialog.rs`
  1. Replace the manual discard warning window with `AkhDiscardDialog`.
  2. Keep the existing discard warning text and close-guard behavior unchanged.
  3. Preserve the Escape-to-close behavior for the discard prompt.

### Types, Classes, and Functions

#### Update

- `show_discard_report_changes_dialog` in `src/ui/new_report_dialog.rs`
  - Kind: function
  - Current signature: `fn show_discard_report_changes_dialog(dialog: &gtk::Window, close_allowed: Rc<Cell<bool>>)`
  - New signature: unchanged
  - Required changes:
    1. Build and present `AkhDiscardDialog` instead of manually assembling the warning window.
    2. Keep the current discard message text unchanged.
    3. Preserve the existing close-guard mutation when discard is chosen.
  - Behavior to preserve:
    - the prompt remains modal for the report editor window
    - the prompt still closes on Escape and on Cancel

### Tests

None. No automated test is required for this ticket because the change is a narrow wiring update that is covered by the existing report-editor and app-level verification commands.

## Implementation Instructions

1. Replace the hand-built discard prompt in `show_discard_report_changes_dialog(...)` with `AkhDiscardDialog`.
2. Keep the existing discard warning text unchanged.
3. Keep the existing close-guard behavior in `new_report_dialog.rs`.
4. Preserve Escape-to-close behavior for the prompt.

## Acceptance Criteria

- [ ] `show_discard_report_changes_dialog(...)` uses `AkhDiscardDialog` instead of building its own GTK window.
- [ ] The prompt still shows the existing discard warning text and a single `Discard Changes` action.
- [ ] Cancel and Escape still dismiss only the prompt.
- [ ] Discard still allows the report editor dialog to close.

## Out of Scope

- Do not change the report editor close-guard logic.
- Do not modify any other report-editor dialogs in this ticket.
- Do not convert the app-level dirty-report dialogs yet.
- Do not convert any other dialogs in this ticket.

# Verification

Run these checks after implementing this ticket:

1. Run the report-editor tests:
   `cargo test ui::new_report_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the shared Blueprint widget tests:
   `cargo test ui::blueprint -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
