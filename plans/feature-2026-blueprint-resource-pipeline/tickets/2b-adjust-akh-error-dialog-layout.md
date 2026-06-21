# Ticket: Adjust AkhErrorDialog to use a window title, subtitle, and plain body text

Depends on: `tickets/2a-create-akh-error-dialog-widget.md`

## Summary

Refine `AkhErrorDialog` so the top-level dialog title stays in the window chrome, while the dialog body can show an optional bold subtitle above the error message. This makes the layout read more naturally for error dialogs and removes the redundant title text from the dialog content itself.

Update the query-tab error flow to use the new subtitle field when it shows a rename failure, and keep the plain error message text unchanged.

## Current Behavior

`AkhErrorDialog` currently renders the same title text twice: once in the GTK window chrome and once inside the dialog body. The body title is centered and the body message is styled like dim secondary text. The footer also carries extra spacing from the current status-page-style layout.

`src/ui/report_editor/query_tab.rs` still passes the query-action title directly into the dialog body title, so the dialog says the action name twice instead of using a window title plus a short explanatory subtitle.

## Desired Behavior

Update the reusable error dialog so it behaves like this:

- The window title is the primary title and defaults to `Error`.
- The dialog body can show an optional subtitle above the message.
- The subtitle is bold and slightly larger than the default body text.
- The subtitle and message are both left aligned.
- The subtitle is omitted entirely when the caller does not supply one.
- The error message uses the standard body text color, not a dim secondary-text style.
- The footer spacing is tightened so the button row sits flush with the body layout instead of looking padded underneath.

For the query-tab rename error path, use:

- window title: `Error`
- subtitle: `Unable to rename query`
- error message: the existing validation text returned by `rename_report_query(...)`

Keep the button label and modal behavior unchanged.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Add support for an optional subtitle separate from the window title.
  2. Keep the window title default at `Error`, but stop rendering that same title as body text.
  3. Update the existing tests to assert the new subtitle/body split instead of the old title-in-body layout.

- `src/ui/blueprint/error_dialog/error_dialog.blp`
  1. Remove the in-layout title label and replace it with an optional subtitle label.
  2. Left align the subtitle and message text.
  3. Replace the current status-page-style spacing with a tighter custom box layout so the footer does not have extra padding below it.

- `src/ui/report_editor/query_tab.rs`
  1. Update the query rename error path to set the dialog subtitle to `Unable to rename query`.
  2. Keep the window title as `Error`.
  3. Leave the existing error message text unchanged.

### Types, Classes, and Functions

#### Update

- `AkhErrorDialog` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: GTK subclass / dialog window wrapper
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Add a subtitle setter that controls the optional body heading.
    2. Keep the window title as the `gtk::Window` title only.
    3. Preserve the existing plain-text, markup, icon, and button-label behavior.
  - Behavior to preserve:
    - the action button still closes the dialog
    - the dialog still works modally and non-modally

- `show_query_error_dialog` usage in `src/ui/report_editor/query_tab.rs`
  - Kind: function call site
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Pass `Error` as the window title.
    2. Pass `Unable to rename query` as the optional subtitle for rename failures.
    3. Keep the existing validation error message text as the dialog body.

#### Create

- `with_subtitle` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: method
  - Signature: `pub fn with_subtitle(self, subtitle: impl Into<String>) -> Self`
  - Visibility/export: exported
  - Inputs: optional subtitle string
  - Output/return value: the same dialog with the subtitle configured
  - Behavior:
    - show the subtitle label when a subtitle is supplied
    - hide the subtitle label when no subtitle is supplied
    - render the subtitle in bold, slightly larger body text

### Tests

#### Update

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Existing test name: `constructs_with_default_title_button_and_plain_message`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Stop asserting that the body contains the window title text.
    2. Assert that the subtitle is hidden by default.
    3. Keep the existing title, message, icon, and button-label assertions.
  - Expect:
    - the title remains in the window chrome
    - the body message remains plain text
    - no subtitle is shown by default
  - Existing behavior to preserve:
    - the default button label remains `OK`

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Existing test name: `supports_custom_title_button_icon_and_markup_message`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update the title assertion so it checks the window title only.
    2. Add assertions for the optional subtitle behavior when the setter is used.
    3. Keep the markup-message and icon assertions in place.
  - Expect:
    - the window title and body subtitle are configured independently
    - markup still renders through the body message label
  - Existing behavior to preserve:
    - the icon area still appears when an icon name is supplied

- Test file: `src/ui/report_editor/query_tab.rs`
  - Existing test name: `show_query_error_dialog_uses_akh_error_dialog`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that the dialog window title is `Error`.
    2. Assert that the subtitle is `Unable to rename query`.
    3. Keep the existing message and modal assertions.
  - Expect:
    - the query-tab rename error uses the shared dialog with the new title/subtitle split
  - Existing behavior to preserve:
    - the query error dialog still presents modally for the supplied parent

## Implementation Instructions

1. Update the Blueprint-backed error dialog so the body layout uses an optional subtitle above the error message rather than duplicating the window title.
2. Keep the window title as the `gtk::Window` title and default it to `Error`.
3. Make the subtitle optional and hidden when not provided.
4. Style the subtitle as bold, slightly larger text, and keep the error message as normal body text aligned to the left.
5. Tighten the footer spacing so the bottom button row does not leave a large blank band under the content.
6. Update the query-tab rename error path to use the new `Unable to rename query` subtitle while leaving the validation error message intact.
7. Adjust the existing tests so they assert the new window-title/subtitle/body split.

## Acceptance Criteria

- [x] `AkhErrorDialog` shows `Error` only in the window chrome, not in the dialog body.
- [x] `AkhErrorDialog` can display an optional bold subtitle above the error message.
- [x] The dialog message uses normal body text styling and remains left aligned.
- [x] The footer spacing is tightened compared to the current status-page-style layout.
- [x] The query-tab rename error uses window title `Error`, subtitle `Unable to rename query`, and the existing validation message body.

## Out of Scope

- Do not convert any other legacy dialogs in this ticket.
- Do not change the dialog button label or modal behavior.
- Do not change the shared Blueprint pipeline or build setup.
- Do not move legacy widgets into `src/ui/legacy/` yet.
- Do not add new Blueprint widgets outside the error dialog scope.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted Blueprint dialog tests:
   `cargo test ui::blueprint::error_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the query-tab tests that cover the renamed-error integration:
   `cargo test ui::report_editor::query_tab -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
