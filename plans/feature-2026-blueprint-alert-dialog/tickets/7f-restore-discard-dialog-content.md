# Ticket: Restore the discard dialog content widget attachment

Depends on: `tickets/7e-align-escape-handler-with-helper.md`

## Summary

Plain English: the reusable discard dialog is still constructing its Blueprint content widget, but the window never actually adopts that widget as its child. That makes the dialog open as a blank white shell even though the message text, buttons, and callbacks are configured correctly.

This ticket restores the missing content attachment so `AkhDiscardDialog` again shows the Blueprint layout inside the modal window. It also adds a regression test that proves the window owns a child widget.

## Current Behavior

`AkhDiscardDialog::new()` creates an `AkhDiscardDialogContent`, populates its subtitle, description, message, and footer labels, and then builds the wrapper `gtk::Window`.

The window does not call `set_child(Some(&content))`, so the dialog opens with its title bar but no visible body content. The delete-query confirmation dialog in `src/ui/report_editor/query_tab.rs` uses this wrapper, so the query-delete flow currently shows a blank white window instead of the discard layout.

## Desired Behavior

After this change:

- `AkhDiscardDialog::new()` must attach the Blueprint content widget to the owned window with `window.set_child(Some(&content))`.
- The discard dialog window must again display the subtitle, description, message body, separator, and footer buttons from the Blueprint layout.
- The discard dialog tests must verify that the window has a child widget after construction.
- The query-delete confirmation path must still build the same discard dialog wrapper and should continue to receive a window that contains visible content.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/discard_dialog/mod.rs`
  1. Call `window.set_child(Some(&content))` after the content widget is configured and before the Escape controller is installed.
  2. Preserve the current Escape controller behavior, button wiring, and modal wrapper behavior unchanged.
  3. Update the discard-dialog unit test so it asserts that the constructed window has a child widget.

- `src/ui/report_editor/query_tab.rs`
  1. Update the existing delete-query dialog test to assert that the constructed discard dialog window has a child widget.
  2. Preserve the existing assertions for title, message text, description text, and button labels unchanged.
  3. Do not change the delete-query behavior itself.

### Types, Classes, and Functions

#### Update

- `AkhDiscardDialog::new()` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Attach the `AkhDiscardDialogContent` to the window with `window.set_child(Some(&content))`.
    2. Keep the existing modal wrapper setup, default title, description, and controller installation unchanged.
    3. Do not alter the `with_esc_closable(...)` contract in this ticket.
  - Behavior to preserve:
    - The dialog still uses the Blueprint content widget.
    - The dialog still installs the Escape controller on the wrapper window.

- `constructs_discard_dialog_with_extra_content_and_footer_actions` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: test
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Add an assertion that `dialog.window().child()` is `Some(...)`.
    2. Keep the existing assertions for title, description, message text, and footer labels.
    3. Do not change the test setup or fixture data.
  - Behavior to preserve:
    - The test still proves the discard dialog builds with the expected default text and button labels.

- `show_delete_query_confirmation_dialog_uses_akh_discard_dialog` in `src/ui/report_editor/query_tab.rs`
  - Kind: test
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Add an assertion that the returned discard dialog window has a child widget.
    2. Keep the existing assertions for title, message text, description text, and button labels.
    3. Do not change the query-delete call site.
  - Behavior to preserve:
    - The query-delete dialog still uses `AkhDiscardDialog` for its modal confirmation flow.

### Tests

#### Update

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Existing test name: `constructs_discard_dialog_with_extra_content_and_footer_actions`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Add an assertion that `dialog.window().child()` returns `Some(...)`.
    2. Keep the existing label and visibility assertions intact.
    3. Confirm the discard dialog still constructs successfully under `#[gtk::test]`.
  - Expect:
    - The discard dialog window owns the Blueprint content widget.
  - Existing behavior to preserve:
    - The test still covers the default title, description, message, and footer labels.

- Test file: `src/ui/report_editor/query_tab.rs`
  - Existing test name: `show_delete_query_confirmation_dialog_uses_akh_discard_dialog`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Add an assertion that the dialog window has a child widget after construction.
    2. Keep the existing query-delete title, description, and button label assertions.
    3. Keep the test focused on the discard-dialog wrapper used by query deletion.
  - Expect:
    - The query-delete confirmation dialog still uses `AkhDiscardDialog`, and that wrapper actually contains visible content.
  - Existing behavior to preserve:
    - The delete-query dialog continues to carry the correct text and button labels.

## Implementation Instructions

1. In `src/ui/blueprint/discard_dialog/mod.rs`, attach the content widget to the window with `window.set_child(Some(&content))` immediately after the content is configured.
2. Do not change the dialog layout or the Escape handling contract in this ticket.
3. Update the discard-dialog unit test so it verifies that the wrapper window has a child widget.
4. Update the query-tab delete-dialog unit test so it also verifies that the discard dialog window has a child widget.
5. Keep the existing button labels, message text, description text, and controller behavior unchanged.

## Acceptance Criteria

- [ ] `AkhDiscardDialog::new()` attaches its Blueprint content widget to the owned window.
- [ ] The discard dialog body is visible again when the dialog is opened.
- [ ] The discard-dialog unit test verifies that the window has a child widget.
- [ ] The query-tab delete-dialog unit test verifies that the discard dialog window has a child widget.

## Out of Scope

- Do not change the Escape handling contract in this ticket.
- Do not redesign the discard dialog layout.
- Do not change the query-delete action flow or the delete confirmation labels.
- Do not modify any other reusable dialog wrappers.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted discard-dialog tests:
   `cargo test ui::blueprint::discard_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the targeted query-tab dialog tests:
   `cargo test ui::report_editor::query_tab -- --nocapture`
   - Expect the command to exit successfully.

3. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
