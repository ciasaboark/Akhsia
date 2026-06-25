# Ticket: Convert the query delete confirmation to the discard dialog

Depends on: None

## Summary

Replace the inline query-delete confirmation window with the reusable `AkhDiscardDialog`. The query editor should keep the current warning copy, including the extra SQL-specific explanation when the query already contains SQL text, while moving the shell and destructive buttons to the shared discard dialog.

This ticket only covers the delete confirmation shown from the report editor query tab.

## Current Behavior

`show_delete_query_confirmation_dialog(...)` in `src/ui/report_editor/query_tab.rs` still creates a custom `gtk::Window` with a manual warning message, a `Cancel` button, and a destructive `Delete` button.

## Desired Behavior

`show_delete_query_confirmation_dialog(...)` must use `AkhDiscardDialog` instead of a custom `gtk::Window`.

The dialog must:

- keep the title `Delete Query`
- show the message `Delete query '{query.name}'?`
- preserve the current SQL-specific detail text:
  - `This cannot be undone.`
  - `This query contains SQL text. Deleting it will also delete that SQL. This cannot be undone.`
- use `Cancel` as the cancel label
- use `Delete` as the discard label
- keep the save button hidden
- invoke the existing `on_confirm` callback when the discard action is chosen
- close on cancel and discard
- remain modal relative to the supplied parent window

## Implementation Inventory

### Files to Change

- `src/ui/report_editor/query_tab.rs`
  1. Replace the custom `gtk::Window` construction in `show_delete_query_confirmation_dialog(...)` with `AkhDiscardDialog`.
  2. Preserve the conditional SQL-specific detail text when mapping the old layout to the discard dialog body.
  3. Remove any now-unused inline footer/button construction code from the helper.

### Types, Classes, and Functions

#### Update

- `show_delete_query_confirmation_dialog(...)` in `src/ui/report_editor/query_tab.rs`
  - Kind: function
  - Current signature: `fn show_delete_query_confirmation_dialog<F>(parent: &gtk::Window, query: &ReportQuery, on_confirm: F) where F: Fn() + 'static`
  - New signature: unchanged
  - Required changes:
    1. Replace the custom GTK window body with `AkhDiscardDialog`.
    2. Convert the existing query name and detail text into the discard dialog's message and description fields.
    3. Wire the discard callback to the existing `on_confirm` closure.
  - Behavior to preserve:
    - The dialog remains modal relative to the query editor.
    - Cancel still closes without deleting the query.
    - Delete still removes the query only after confirmation.

### Tests

#### Create

- Test file: `src/ui/report_editor/query_tab.rs`
  - Test name: `show_delete_query_confirmation_dialog_uses_akh_discard_dialog`
  - Test type: unit
  - Setup:
    - Build the query-delete confirmation dialog for both a query with no SQL text and a query with SQL text.
  - Action:
    - Inspect the returned `AkhDiscardDialog`.
  - Expect:
    - The title is `Delete Query`.
    - The message matches `Delete query '...'?`.
    - The detail text changes according to whether SQL text is present.
    - The cancel label is `Cancel`.
    - The discard label is `Delete`.
    - The save button stays hidden.
  - Mocks/fixtures:
    - Two sample `ReportQuery` values, one with empty SQL and one with non-empty SQL.
  - Existing behavior to preserve:
    - The existing query error dialog test must keep covering `AkhErrorDialog`.

## Implementation Instructions

1. Replace the inline window creation in `show_delete_query_confirmation_dialog(...)` with `AkhDiscardDialog`.
2. Preserve the conditional SQL detail text by mapping it into the discard dialog's message and description fields in a way that keeps the same information visible to the user.
3. Use `with_title`, `with_message`, `with_description`, `with_cancel_label`, `with_discard_label`, and discard callback wiring to preserve the existing warning flow.
4. Keep the dialog simple and destructive-confirmation focused; do not introduce extra body widgets.
5. Update the query-tab test coverage so it verifies the discard dialog configuration instead of the old custom window.

## Acceptance Criteria

- [x] The query-delete dialog uses `AkhDiscardDialog`.
- [x] The SQL-specific warning text remains visible to the user.
- [x] The save button remains hidden.
- [x] The query-tab tests verify the discard dialog configuration.

## Out of Scope

- Do not change query rename behavior.
- Do not change query validation behavior.
- Do not alter the delete action itself or the query list refresh flow.
- Do not add custom body widgets to this dialog.
- Do not change the query error dialog helper.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted query-tab test slice:
   `cargo test report_editor::query_tab -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
