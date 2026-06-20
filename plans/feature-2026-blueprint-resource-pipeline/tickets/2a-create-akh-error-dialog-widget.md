# Ticket: Create reusable AkhErrorDialog Blueprint window

Depends on: `tickets/1c-correct-blueprint-smoke-test.md`

## Summary

Create the first production Blueprint-backed dialog widget under `src/ui/blueprint/error_dialog/` and use it for the query-list error dialog path in `src/ui/report_editor/query_tab.rs`.

This ticket establishes the reusable dialog object that later tickets can use for the remaining legacy error dialogs. Keep the legacy dialog implementations in place for now everywhere except the query-tab error dialog path that this ticket updates.

## Current Behavior

`src/ui/report_editor/query_tab.rs` still builds its query error dialog manually with `gtk::Window::builder()`, a vertical box, a label, and an OK button. The app does not yet have a reusable Blueprint-backed error dialog window that can be configured with an optional title, an optional icon, a custom button label, and either plain text or Pango markup.

## Desired Behavior

Add a reusable `AkhErrorDialog` window class backed by a Blueprint template in `src/ui/blueprint/error_dialog/` with these behaviors:

- If the caller does not provide a title, the window title defaults to `Error`.
- The caller must be able to provide message text as plain text or as Pango markup.
- The caller must be able to set the action button label, defaulting to `OK`.
- The caller must be able to provide an optional built-in GTK icon name.
- The caller must be able to show the window non-modally or modally relative to an existing parent window.
- The OK/action button must close the window.

Use the new dialog in `src/ui/report_editor/query_tab.rs` so the query error dialog path opens the Blueprint-backed `AkhErrorDialog` at runtime instead of constructing its own window tree.

Keep the other legacy error dialog call sites unchanged in this ticket.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Add the Blueprint component module so the new dialog lives under `src/ui/blueprint/`.
  2. Keep the new Blueprint widgets isolated from the legacy widget modules for now.

- `src/ui/blueprint/error_dialog/mod.rs`
  1. Add the `AkhErrorDialog` GTK subclass and its builder-style API.
  2. Implement the dialog window behavior, including the default title, optional icon name, configurable button label, markup/plain-text message handling, and `show` / `show_modal` helpers.
  3. Add unit tests for the widget behavior in the same module.

- `src/ui/blueprint/error_dialog/error_dialog.blp`
  1. Define the dialog layout in Blueprint DSL.
  2. Include the title area, message body, optional icon area, separator, and footer button row.
  3. Bind template children so the Rust wrapper can drive the UI at runtime.

- `src/ui/mod.rs`
  1. Export the new `blueprint` module so the dialog widget can be referenced from the rest of the app.
  2. Leave the legacy widgets in their current locations for now.

- `src/ui/report_editor/query_tab.rs`
  1. Replace the local `show_query_error_dialog` window construction with the new `AkhErrorDialog`.
  2. Preserve the existing title and error text behavior for the query-tab error flow.
  3. Keep the rest of the query-tab dialog code unchanged.

### Types, Classes, and Functions

#### Create

- `AkhErrorDialog` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: GTK subclass / dialog window wrapper
  - Signature: `pub struct AkhErrorDialog`
  - Visibility/export: exported from the `src/ui/blueprint/error_dialog` module
  - Inputs:
    - required message text
    - optional title
    - optional icon name
    - optional button label
    - plain-text or Pango-markup message mode
  - Output/return value: a configured modal or non-modal dialog window
  - Behavior:
    - defaults title to `Error`
    - defaults button label to `OK`
    - closes when the action button is clicked
    - supports plain-text messages and markup messages
    - can present itself modally relative to a parent window
  - Errors/exceptions:
    - Must not throw
  - Usage:
    - Used by `src/ui/report_editor/query_tab.rs` for query error dialogs

- `new` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: function / constructor
  - Signature: `pub fn new(message_text: impl Into<String>) -> Self`
  - Visibility/export: exported
  - Inputs: plain-text error message
  - Output/return value: a dialog configured with the default title and button label
  - Behavior:
    - stores the message text as plain text by default
    - leaves the dialog non-modal until `show_modal` is called

- `with_title` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: method
  - Signature: `pub fn with_title(self, title: impl Into<String>) -> Self`
  - Visibility/export: exported
  - Inputs: optional override title string
  - Output/return value: the same dialog with the updated window title
  - Behavior:
    - use the provided title when present
    - keep the default `Error` title when not called

- `with_button_label` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: method
  - Signature: `pub fn with_button_label(self, label: impl Into<String>) -> Self`
  - Visibility/export: exported
  - Inputs: custom action-button label
  - Output/return value: the same dialog with the updated button label
  - Behavior:
    - set the footer button text to the provided label
    - keep `OK` as the default when not called

- `with_icon_name` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: method
  - Signature: `pub fn with_icon_name(self, icon_name: impl Into<String>) -> Self`
  - Visibility/export: exported
  - Inputs: built-in GTK icon name
  - Output/return value: the same dialog with the optional icon configured
  - Behavior:
    - show the icon area when an icon name is provided
    - hide the icon area when no icon is provided

- `with_markup_message` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: method
  - Signature: `pub fn with_markup_message(self, markup: impl Into<String>) -> Self`
  - Visibility/export: exported
  - Inputs: Pango markup string
  - Output/return value: the same dialog with markup rendering enabled for the message
  - Behavior:
    - render the message as markup
    - allow callers to emphasize text with bold, underline, color spans, and similar Pango formatting

- `show` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: method
  - Signature: `pub fn show(self)`
  - Visibility/export: exported
  - Inputs: none
  - Output/return value: none
  - Behavior:
    - present the dialog non-modally
    - keep the existing window state otherwise unchanged

- `show_modal` in `src/ui/blueprint/error_dialog/mod.rs`
  - Kind: method
  - Signature: `pub fn show_modal<W: IsA<gtk::Window>>(self, parent: &W)`
  - Visibility/export: exported
  - Inputs: parent window to set as transient
  - Output/return value: none
  - Behavior:
    - set the dialog modal
    - set the dialog transient for the provided parent
    - present the dialog

#### Update

- `show_query_error_dialog` in `src/ui/report_editor/query_tab.rs`
  - Kind: function
  - Current signature: `fn show_query_error_dialog(parent: &gtk::Window, title: &str, message: &str)`
  - New signature: unchanged
  - Required changes:
    1. Replace the manual `gtk::Window::builder()` layout with `AkhErrorDialog`.
    2. Preserve the existing title and message values.
    3. Present the new dialog modally relative to the existing parent window.
  - Behavior to preserve:
    - the query error still opens as a modal dialog
    - the existing error message text still appears to the user

### Tests

#### Create

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Test name: `constructs_with_default_title_button_and_plain_message`
  - Test type: unit
  - Setup:
    - Initialize GTK through `#[gtk::test]`.
    - Construct `AkhErrorDialog::new("Plain message")` without overriding any optional settings.
  - Action:
    - Inspect the dialog window and template children after construction.
  - Expect:
    - The title defaults to `Error`.
    - The action button label defaults to `OK`.
    - The message is visible through the template child used for the body text.
    - No optional icon is shown by default.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The dialog must still be constructible in a unit test without running the full application.

- Test file: `src/ui/blueprint/error_dialog/mod.rs`
  - Test name: `supports_custom_title_button_icon_and_markup_message`
  - Test type: unit
  - Setup:
    - Initialize GTK through `#[gtk::test]`.
    - Construct `AkhErrorDialog::new("ignored plain text")`.
  - Action:
    - Apply a custom title, custom button label, optional icon name, and markup message.
  - Expect:
    - The dialog title changes to the custom value.
    - The action button label changes to the custom value.
    - The icon area becomes visible when an icon name is provided.
    - The message label accepts markup text.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The default title and button label remain unchanged when the custom setters are not called.

- Test file: `src/ui/report_editor/query_tab.rs`
  - Test name: `show_query_error_dialog_uses_akh_error_dialog`
  - Test type: unit
  - Setup:
    - Initialize GTK through `#[gtk::test]`.
    - Create a minimal parent window.
  - Action:
    - Call `show_query_error_dialog(...)` with a sample title and message.
  - Expect:
    - The dialog is created through `AkhErrorDialog`.
    - The dialog is modal and transient for the parent.
    - The query error dialog still presents successfully.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The query-tab error flow still opens a modal window and closes on its action button.

## Implementation Instructions

1. Create the `src/ui/blueprint/error_dialog/` module as the first production Blueprint-backed widget under the `src/ui/blueprint/` tree.
2. Implement `AkhErrorDialog` as a GTK composite-template window, not as a `relm4::widget_template` example.
3. Use Blueprint DSL in `error_dialog.blp` and keep the layout logic entirely in the Blueprint template plus the Rust wrapper.
4. Make the title, button label, and icon name configurable while keeping the defaults `Error` and `OK` and no icon.
5. Support plain text through the default message path and Pango markup through the markup-specific setter.
6. Wire the dialog into `show_query_error_dialog` so one real runtime dialog path uses the new widget immediately.
7. Keep the legacy dialog implementations in their current modules for now; do not move them into `src/ui/legacy/` yet.

## Acceptance Criteria

- [x] `AkhErrorDialog` exists under `src/ui/blueprint/error_dialog/` and is backed by a Blueprint template.
- [x] The dialog defaults to the title `Error`, the button label `OK`, and no icon when those options are not provided.
- [x] The dialog accepts both plain-text messages and Pango markup messages.
- [x] `show_query_error_dialog(...)` uses `AkhErrorDialog` at runtime instead of manually building its own window tree.
- [x] The query-tab error dialog still presents modally relative to its parent window.

## Out of Scope

- Do not convert the other legacy error dialogs in `src/app.rs`, `src/ui/manage_connections.rs`, `src/ui/about_window.rs`, or `src/ui/new_report_dialog.rs` yet.
- Do not move legacy widgets into `src/ui/legacy/` yet.
- Do not convert unrelated dialogs or windows in this ticket.
- Do not add a custom Blueprint build pipeline or change how the template compiler is invoked.
- Do not change the existing error-dialog CSS helper unless the new widget needs it directly.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted Blueprint widget tests:
   `cargo test ui::blueprint::error_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the query-tab tests that cover the runtime integration:
   `cargo test ui::report_editor::query_tab -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
