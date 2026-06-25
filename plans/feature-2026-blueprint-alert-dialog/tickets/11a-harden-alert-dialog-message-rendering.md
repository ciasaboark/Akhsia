# Ticket: Harden alert dialog message rendering

Depends on: None

## Summary

The reusable alert dialog currently treats the string passed to `AkhAlertDialog::with_message` as Pango markup. That is unsafe for dialogs that display untrusted data such as report/query names, connection names, or parser-generated validation text. Change the dialog so the default string path renders plain text, and keep markup support available only through an explicit markup-specific API.

## Current Behavior

`AkhAlertDialogContent::set_message_body` enables markup on the body label and passes the supplied string to `set_markup`. The branch uses `AkhAlertDialog::with_message` for delete confirmations, validation warnings, and missing-connection warnings. Those call sites pass user-controlled strings directly, so `<...>` sequences are interpreted as markup instead of text.

## Desired Behavior

`AkhAlertDialog::with_message` must render its string input as literal text, not markup. Strings containing `<`, `>`, `&`, quotes, or other Pango markup syntax must appear unchanged in the dialog body.

If the dialog still needs markup for trusted copy, an explicit markup-only API must exist and must be used only for trusted internal strings.

The dialog body widget, footer layout, button callbacks, and Escape handling must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Change the default message-body path to plain-text rendering by using the label text API rather than `set_markup`.
  2. Add an explicit markup-only message helper and builder method so trusted formatted copy can still be rendered intentionally.
  3. Update the module docs and tests so plain-text rendering is the default and markup rendering is covered by a dedicated test.

### Types, Classes, and Functions

#### Update

- `AkhAlertDialogContent::set_message_body` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: method
  - Current signature: `fn set_message_body(&self, message: &str)`
  - New signature: unchanged
  - Required changes:
    1. Render the supplied string as plain text.
    2. Ensure markup characters are not interpreted.
    3. Keep wrapping, alignment, and selectability unchanged.

- `AkhAlertDialog::with_message` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: method
  - Current signature: `pub(crate) fn with_message(mut self, message: impl AsRef<str>) -> Self`
  - New signature: unchanged
  - Required changes:
    1. Continue to accept the same input types.
    2. Route the text through the plain-text body path.
    3. Keep the builder chaining behavior unchanged.

#### Create

- `AkhAlertDialogContent::set_markup_message_body` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: method
  - Signature: `fn set_markup_message_body(&self, markup: &str)`
  - Visibility/export: private or crate-visible as needed by the builder
  - Inputs: trusted Pango markup only
  - Output/return value: none
  - Behavior:
    - Preserve the current markup-rendering behavior.
    - Use `set_use_markup(true)` and `set_markup(...)`.
    - Do not call this helper from the untrusted default message path.

- `AkhAlertDialog::with_markup_message` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: method
  - Signature: `pub(crate) fn with_markup_message(mut self, markup: impl AsRef<str>) -> Self`
  - Visibility/export: crate-visible
  - Inputs: trusted Pango markup only
  - Output/return value: `Self`
  - Behavior:
    - Render the supplied trusted string as Pango markup.
    - Keep the rest of the builder behavior unchanged.

### Tests

#### Update

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Existing test name: `constructs_alert_dialog_with_body_host_and_footer_button_row`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Switch the sample message used in this test to the explicit markup-only API.
    2. Keep the existing host/button assertions unchanged.
    3. Continue to verify that the markup rendering path still works for trusted copy.

#### Create

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Test name: `renders_plain_text_messages_without_interpreting_markup`
  - Test type: unit
  - Setup:
    - Build an `AkhAlertDialog` with a message containing markup-like text such as `<b>Danger</b> & more`.
  - Action:
    - Read the rendered label text and markup mode from the dialog body.
  - Expect:
    - The visible text matches the input literally.
    - The label is not in markup mode.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The dialog still creates a body widget and footer area.

## Implementation Instructions

1. Edit `src/ui/blueprint/alert_dialog/mod.rs` only.
2. Make the default string-based alert body path treat input as plain text.
3. Add a separate explicit markup API for trusted formatted copy.
4. Update the existing alert-dialog unit tests so one test covers the explicit markup path and one test covers literal rendering of markup-like characters.
5. Do not change the caller files in this ticket; the current branch call sites already pass plain warning text and should continue to compile unchanged.
6. Do not change the dialog window size, footer layout, button callbacks, or Escape handling.

## Acceptance Criteria

- [ ] `AkhAlertDialog::with_message` shows literal text for strings containing markup syntax.
- [ ] A dedicated explicit API still exists for trusted markup messages.
- [ ] The alert-dialog unit tests prove both literal text rendering and explicit markup rendering.
- [ ] The project still builds and the alert-dialog test module passes.

## Out of Scope

- Do not change `src/app.rs`.
- Do not change `src/ui/new_report_dialog.rs`.
- Do not change `src/ui/report_editor/query_tab.rs`.
- Do not change `src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs`.
- Do not change dialog layout, modal behavior, or button wiring.
- Do not change unrelated dialogs or other plan files.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted alert-dialog tests:
   `cargo test ui::blueprint::alert_dialog -- --nocapture`
   - Expect the command to exit successfully and the alert-dialog unit tests to pass.

2. Run a full build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
