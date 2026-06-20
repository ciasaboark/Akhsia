# Ticket: Wire the single-report dirty dialog to AkhDiscardDialog

Depends on: `tickets/4a-create-akh-discard-dialog.md`

## Summary

Update the single-report unsaved-changes flow in `src/app.rs` so `show_dirty_report_dialog(...)` uses the reusable `AkhDiscardDialog` widget created by the previous ticket. This ticket should keep the existing close/save/discard resolution logic and only replace the dialog shell.

## Current Behavior

`show_dirty_report_dialog(...)` in `src/app.rs` still builds its own GTK window manually.

The helper is used when a single report has unsaved changes and the user closes the report or exits the application.

## Desired Behavior

Refactor the single-report dirty prompt so it opens `AkhDiscardDialog` instead of building a standalone window.

Required behavior:

- The dialog title must remain `Unsaved Changes`.
- The body text must remain the existing report-specific save prompt.
- The dialog must still show `Cancel`, `Discard Changes`, and `Save Changes` actions.
- Clicking `Cancel` must emit the existing cancel decision and close only the prompt.
- Clicking `Discard Changes` must emit the existing discard decision and close only the prompt.
- Clicking `Save Changes` must emit the existing save decision and close only the prompt.
- The prompt must remain modal relative to the parent application window.

Do not change how the app resolves the dirty-report decision after the prompt closes.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Replace the manual single-report dirty prompt with `AkhDiscardDialog`.
  2. Keep the current report-title-dependent prompt text unchanged.
  3. Preserve the existing `ResolveCloseDirtyReport` dispatch for cancel, discard, and save.

### Types, Classes, and Functions

#### Update

- `show_dirty_report_dialog` in `src/app.rs`
  - Kind: function
  - Current signature: `fn show_dirty_report_dialog(parent: &gtk::ApplicationWindow, report_id: u64, report_title: &str, final_action: PostCloseAction, input_sender: relm4::Sender<AppInput>)`
  - New signature: unchanged
  - Required changes:
    1. Build and present `AkhDiscardDialog` instead of manually assembling the window.
    2. Keep the current prompt text generation unchanged.
    3. Preserve the three-way cancel/discard/save resolution logic.
  - Behavior to preserve:
    - the prompt stays modal for the parent window
    - the prompt still closes when the user chooses any of the three actions

### Tests

None. No automated test is required for this ticket because the change is a narrow wiring update that is covered by the existing app-level verification commands.

## Implementation Instructions

1. Replace the hand-built single-report dirty prompt in `show_dirty_report_dialog(...)` with `AkhDiscardDialog`.
2. Keep the current title and prompt text unchanged.
3. Keep the existing cancel/discard/save resolution behavior in `app.rs`.
4. Preserve modal presentation relative to the parent application window.

## Acceptance Criteria

- [ ] `show_dirty_report_dialog(...)` uses `AkhDiscardDialog` instead of building its own GTK window.
- [ ] The prompt still shows the existing unsaved-changes text and the Cancel/Discard Changes/Save Changes actions.
- [ ] Cancel, Discard Changes, and Save Changes still emit the same app decisions as before.
- [ ] The prompt remains modal relative to the parent window.

## Out of Scope

- Do not change the app-level dirty-report resolution logic.
- Do not modify the multi-report exit prompt in this ticket.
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
