# Ticket: Wire the multi-report dirty dialog to AkhDiscardDialog

Depends on: `tickets/4a-create-akh-discard-dialog.md`

## Summary

Update the application exit flow in `src/app.rs` so `show_dirty_reports_exit_dialog(...)` uses the reusable `AkhDiscardDialog` widget created by the previous ticket. This ticket should keep the existing multi-report decision logic and only replace the dialog shell.

## Current Behavior

`show_dirty_reports_exit_dialog(...)` in `src/app.rs` still builds its own GTK window manually, including the intro text, the bullet list of dirty report titles, and the Cancel/Discard All/Save All footer buttons.

The helper is used when the application is closing and more than one report has unsaved changes.

## Desired Behavior

Refactor the multi-report exit prompt so it opens `AkhDiscardDialog` instead of building a standalone window.

Required behavior:

- The dialog title must remain `Unsaved Changes`.
- The intro text must remain the existing unsaved-changes explanation.
- The list of dirty report titles must remain visible in the dialog body.
- The dialog must still show `Cancel`, `Discard All`, and `Save All` actions.
- Clicking `Cancel` must emit the existing cancel decision and close only the prompt.
- Clicking `Discard All` must emit the existing discard-all decision and close only the prompt.
- Clicking `Save All` must emit the existing save-all decision and close only the prompt.
- The prompt must remain modal relative to the parent application window.

Do not change how the app resolves the exit decision after the prompt closes.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Replace the manual multi-report dirty prompt with `AkhDiscardDialog`.
  2. Keep the current intro text and dirty-report title list unchanged.
  3. Preserve the existing `ResolveExitDirtyReports` dispatch for cancel, discard-all, and save-all.

### Types, Classes, and Functions

#### Update

- `show_dirty_reports_exit_dialog` in `src/app.rs`
  - Kind: function
  - Current signature: `fn show_dirty_reports_exit_dialog(parent: &gtk::ApplicationWindow, report_titles: &[String], input_sender: relm4::Sender<AppInput>)`
  - New signature: unchanged
  - Required changes:
    1. Build and present `AkhDiscardDialog` instead of manually assembling the window.
    2. Keep the current intro text and title list unchanged.
    3. Preserve the three-way cancel/discard-all/save-all resolution logic.
  - Behavior to preserve:
    - the prompt stays modal for the parent window
    - the prompt still closes when the user chooses any of the three actions

### Tests

None. No automated test is required for this ticket because the change is a narrow wiring update that is covered by the existing app-level verification commands.

## Implementation Instructions

1. Replace the hand-built multi-report dirty prompt in `show_dirty_reports_exit_dialog(...)` with `AkhDiscardDialog`.
2. Keep the current intro text and bullet list of dirty report titles unchanged.
3. Keep the existing cancel/discard-all/save-all resolution behavior in `app.rs`.
4. Preserve modal presentation relative to the parent application window.

## Acceptance Criteria

- [ ] `show_dirty_reports_exit_dialog(...)` uses `AkhDiscardDialog` instead of building its own GTK window.
- [ ] The prompt still shows the existing unsaved-changes intro text and the dirty report title list.
- [ ] Cancel, Discard All, and Save All still emit the same app decisions as before.
- [ ] The prompt remains modal relative to the parent window.

## Out of Scope

- Do not change the app-level dirty-report resolution logic.
- Do not modify the single-report dirty prompt in this ticket.
- Do not change any other app dialogs in this ticket.
- Do not convert any other dialogs in this ticket.

# Verification

Run these checks after implementing this ticket:

1. Run the app-level tests:
   `cargo test app:: -- --nocapture`
   - Expect the command to exit successfully.

2. Run the shared Blueprint widget tests:
   `cargo test ui::blueprint -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
