# Ticket: Restore the report-specific prompt text in `show_dirty_report_dialog`

Depends on: `tickets/4c-wire-single-report-dirty-dialog.md`, `tickets/4d-wire-exit-dirty-dialog.md`

## Summary

Restore the original report-specific prompt message in `show_dirty_report_dialog(...)` so the reusable discard dialog still tells the user which report has unsaved changes and whether the prompt is being used for closing a report or exiting the application.

The existing dialog shell from ticket 4c/4d should remain in place. This ticket only restores the missing message content that was lost when the call site switched to `AkhDiscardDialog`.

## Current Behavior

`show_dirty_report_dialog(...)` in `src/app.rs` currently constructs `AkhDiscardDialog` with an empty message string. The dialog title and button labels are present, but the body text does not identify the report or explain whether the user is closing the report or the whole application.

## Desired Behavior

Restore the original prompt text generation so the dialog body includes:

- the report title
- the report-specific unsaved-changes copy
- the correct action wording for the final action:
  - close the report
  - close the application

Required behavior:

- When the final action is `PostCloseAction::CloseReport(_)`, the message must say the report will be closed after saving.
- When the final action is `PostCloseAction::ExitApplication`, the message must say the application will be closed after saving.
- The dialog title, footer actions, and modal presentation must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Add or restore a small helper that builds the dirty-report prompt text from `report_title` and `final_action`.
  2. Pass the formatted prompt text into `AkhDiscardDialog::new(...)` instead of an empty string.
  3. Keep the existing dialog title, button labels, and callback wiring unchanged.

### Types, Classes, and Functions

#### Create or Update

- `dirty_report_prompt_text` in `src/app.rs`
  - Kind: private helper function
  - Required signature: `fn dirty_report_prompt_text(report_title: &str, final_action: &PostCloseAction) -> String`
  - Required behavior:
    1. Return the original single-report prompt text with the report title embedded.
    2. Use report-closing wording for `PostCloseAction::CloseReport(_)`.
    3. Use application-closing wording for `PostCloseAction::ExitApplication`.
  - Behavior to preserve:
    - the helper must not alter the dialog's callback flow
    - the helper must not change the discard dialog shell

- `show_dirty_report_dialog` in `src/app.rs`
  - Kind: function
  - Required changes:
    1. Call the prompt-text helper before constructing the dialog.
    2. Pass the formatted message into `AkhDiscardDialog::new(...)`.
    3. Leave the existing cancel/discard/save callbacks untouched.

### Tests

#### Update

- Test file: `src/app.rs`
  - Existing test module: `#[cfg(test)] mod tests`
  - New test name: `dirty_report_prompt_text_matches_close_and_exit_copy`
  - Test type: unit
  - Setup:
    - call the helper with a representative report title and both `PostCloseAction::CloseReport(...)` and `PostCloseAction::ExitApplication`
  - Action:
    - compare the returned text against the expected strings
  - Expect:
    - the close-report copy mentions the report title and closing the report
    - the exit-application copy mentions the report title and closing the application

## Implementation Instructions

1. Restore the missing prompt-message generation in `src/app.rs`.
2. Pass the generated message into `AkhDiscardDialog::new(...)`.
3. Keep the dialog structure and callback wiring unchanged.
4. Add a unit test that proves both report-closing and application-closing copy remain correct.
5. Commit the changes after the ticket verifies successfully.

## Acceptance Criteria

- [ ] `show_dirty_report_dialog(...)` passes the report-specific prompt text into `AkhDiscardDialog`.
- [ ] The prompt text includes the report title.
- [ ] The prompt text differs for closing a report versus exiting the application.
- [ ] The existing discard dialog shell and callbacks remain unchanged.

## Out of Scope

- Do not change `show_dirty_reports_exit_dialog(...)` in this ticket.
- Do not change any discard dialog layout in this ticket.
- Do not change any button labels in this ticket.
- Do not change the dirty-report decision flow in this ticket.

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
