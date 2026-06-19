# Ticket: Apply the shared error-dialog background to the SQL validation popup

Depends on: `tickets/5a-shared-error-dialog-background-helper.md`

## Summary

The report editor already shows a dedicated SQL validation popup when the user tries to continue after a validation failure. That popup is part of the query-editing and query-execution flow, but it still uses a plain `gtk::Box` root without the shared opaque error-dialog styling introduced in ticket `5a`.

This ticket applies the same shared opaque background helper to that SQL validation popup so it visually matches the other query-related error dialogs.

## Current Behavior

`show_validation_choice_dialog(...)` in `src/ui/new_report_dialog.rs` builds the SQL validation popup with a plain `gtk::Box` root and no shared error-dialog CSS class. As a result, the popup can inherit the default transparent-looking surface treatment instead of the same solid background used by the other query-related error dialogs.

## Desired Behavior

After this ticket lands:

- `show_validation_choice_dialog(...)` must apply the shared opaque error-dialog helper to its root container.
- The popup's title, body text, button labels, button wiring, layout, and validation behavior must remain unchanged.
- The popup must use the same shared opaque background styling as the other query-related error dialogs added by tickets `5a` and `5b`.

## Implementation Inventory

### Files to Change

- `src/ui/new_report_dialog.rs`
  1. Import the shared error-dialog helper from `crate::ui`.
  2. Add the shared CSS class to the root container built by `show_validation_choice_dialog(...)`.
  3. Call the shared installer before presenting the popup.

### Types, Classes, and Functions

#### Update

- `show_validation_choice_dialog(...)` in `src/ui/new_report_dialog.rs`
  - Kind: function
  - Current signature: `fn show_validation_choice_dialog(parent: &gtk::Window, draft: NewReportDraft, validation_error: ValidationError, editor_buffer: &sourceview5::Buffer, editor_view: &sourceview5::View, mode: &ReportDialogMode, close_allowed: Rc<Cell<bool>>)`
  - New signature: unchanged
  - Required changes:
    1. Add the shared error-dialog CSS class to the root box.
    2. Call the shared installer before `present()`.
    3. Preserve the existing title, message, and button behavior.

### Tests

None. This ticket only changes styling and helper wiring. Verification is covered by the manual UI steps in `# Verification`.

## Implementation Instructions

1. Import the shared error-dialog helper created by ticket `5a-shared-error-dialog-background-helper.md`.
2. Update the SQL validation popup to use the same opaque background class as the other query-related error dialogs.
3. Do not change the popup's copy, validation logic, or button callbacks.

## Acceptance Criteria

- [x] The SQL validation popup uses a solid opaque background.
- [x] The popup layout and actions remain unchanged.

## Out of Scope

- Do not change the report/app error dialog in this ticket.
- Do not change the query-list error dialog in this ticket.
- Do not change the manage-connections error dialog in this ticket.
- Do not change the About-window error dialog in this ticket.
- Do not redesign the popup layout.
- Do not change the wording of any validation message.
- Do not change the GTK test harness.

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
   - Open the report editor.
   - Trigger the SQL validation popup by continuing after a validation failure.
   - Confirm the popup uses a solid opaque background and does not show content bleeding through from the window beneath it.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
