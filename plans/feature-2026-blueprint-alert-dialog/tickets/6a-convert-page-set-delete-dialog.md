# Ticket: Convert the page-set delete confirmation to the discard dialog

Depends on: `tickets/5c-alert-dialog-escape-keypress-disabled.md`

## Summary

Replace the inline page-set delete confirmation window with the reusable `AkhDiscardDialog`. The page-set browser should keep the same warning copy and the same destructive final action, but the dialog shell and footer should come from the shared discard component.

This ticket only covers the delete confirmation shown from the page-set browser.

## Current Behavior

`show_delete_page_set_confirmation_dialog(...)` in `src/ui/workspace/page_layout/editor/page_sets/browser.rs` still creates a custom `gtk::Window` with a manual warning message, a `Cancel` button, and a destructive `Delete` button.

## Desired Behavior

`show_delete_page_set_confirmation_dialog(...)` must use `AkhDiscardDialog` instead of a custom `gtk::Window`.

The dialog must:

- keep the title `Delete Page Set`
- show the message `Delete page set "{page_set.name}"?`
- show the description `This removes the page set from the current page layout view.`
- use `Cancel` as the cancel label
- use `Delete` as the discard label
- keep the save button hidden
- invoke the existing `delete_page_set(...)` behavior when the discard action is chosen
- close on cancel and discard
- remain modal relative to the supplied parent window

## Implementation Inventory

### Files to Change

- `src/ui/workspace/page_layout/editor/page_sets/browser.rs`
  1. Replace the custom `gtk::Window` construction in `show_delete_page_set_confirmation_dialog(...)` with `AkhDiscardDialog`.
  2. Keep the current warning copy and delete callback behavior unchanged.
  3. Remove any now-unused inline footer/button construction code from the helper.

### Types, Classes, and Functions

#### Update

- `show_delete_page_set_confirmation_dialog(...)` in `src/ui/workspace/page_layout/editor/page_sets/browser.rs`
  - Kind: function
  - Current signature: `fn show_delete_page_set_confirmation_dialog<W: IsA<gtk::Widget>>(source_widget: &W, page_set: PageSetSummary, context: DeleteConfirmContext)`
  - New signature: unchanged
  - Required changes:
    1. Replace the custom GTK window body with `AkhDiscardDialog`.
    2. Set the dialog title, message, description, and labels to match the existing page-set delete copy.
    3. Wire the discard callback to the existing delete behavior.
  - Behavior to preserve:
    - The dialog remains modal relative to the page-set browser.
    - Cancel still closes without deleting the page set.
    - Delete still removes the page set only after confirmation.

### Tests

#### Create

- Test file: `src/ui/workspace/page_layout/editor/page_sets/browser.rs`
  - Test name: `show_delete_page_set_confirmation_dialog_uses_akh_discard_dialog`
  - Test type: unit
  - Setup:
    - Build the page-set delete dialog for a sample page set summary.
  - Action:
    - Inspect the returned `AkhDiscardDialog`.
  - Expect:
    - The title is `Delete Page Set`.
    - The message matches `Delete page set "..."?`.
    - The description matches the current page-set delete warning.
    - The cancel label is `Cancel`.
    - The discard label is `Delete`.
    - The save button stays hidden.
  - Mocks/fixtures:
    - A sample `PageSetSummary` value and delete-context state.
  - Existing behavior to preserve:
    - The discard callback still triggers the page-set deletion logic.

## Implementation Instructions

1. Replace the inline window creation in `show_delete_page_set_confirmation_dialog(...)` with `AkhDiscardDialog`.
2. Use `with_title`, `with_message`, `with_description`, `with_cancel_label`, `with_discard_label`, and discard callback wiring to preserve the existing behavior.
3. Keep this dialog simple; do not add extra controls or custom body widgets.
4. Add a focused unit test that verifies the discard dialog configuration.

## Acceptance Criteria

- [x] The page-set delete dialog uses `AkhDiscardDialog`.
- [x] The warning copy and destructive action text stay the same.
- [x] The save button remains hidden.
- [x] The unit test verifies the discard dialog configuration.

## Out of Scope

- Do not change the page-set browser layout.
- Do not change page-set deletion behavior beyond the dialog shell.
- Do not alter page-set validation or add new controls.
- Do not modify any other page-set dialogs.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted page-set browser test slice:
   `cargo test page_layout::editor::page_sets::browser -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
