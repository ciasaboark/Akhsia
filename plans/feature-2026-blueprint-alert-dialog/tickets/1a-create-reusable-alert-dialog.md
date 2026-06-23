# Ticket: Create the reusable Blueprint alert dialog shell

Depends on: None

## Summary

Create one reusable alert dialog component that can be used for generic informational or confirmation-style prompts. The dialog must own the toplevel window shell, body container, and footer button row, while allowing callers to supply either a Pango-markup message or a custom body widget.

The dialog must support three button roles:

- one optional cancel button
- one optional primary button
- any number of optional secondary buttons

The dialog must also allow buttons to be removed and reassigned after creation, and callers must be able to fetch the current button widgets so they can change sensitivity or other GTK properties directly.

## Current Behavior

There is no reusable generic alert dialog component in the Blueprint manage-dialog stack. Existing dialogs are still specialized and are not designed to host arbitrary body widgets with a flexible cancel/primary/secondary button model.

## Desired Behavior

The new alert dialog must provide the following behavior:

- The dialog owns a reusable Blueprint-backed window shell.
- The body can be set with `with_message(...)` or `with_body(...)`.
- `with_message(...)` accepts multi-line Pango-markup text and replaces the current body.
- `with_body(...)` accepts a caller-supplied widget and replaces the current body.
- Buttons are optional.
- `with_cancel_button(...)` installs a single cancel button and its callback.
- `with_primary_button(...)` installs a single primary button and its callback.
- `add_secondary_button(...)` appends one secondary button and its callback.
- Button render order is:
  - cancel button
  - filler space
  - secondary buttons in reverse add order
  - primary button
- The primary button must use GTK’s `suggested-action` style class.
- The dialog must expose the current cancel button and primary button as optional GTK button refs.
- The dialog must expose the secondary buttons as a list of GTK button refs.
- The caller must be able to remove any button role after creation.
- Removing a button that does not exist must be a no-op.
- Reassigning a button role must first remove the existing button and its callback before installing the new button and callback.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Create the reusable alert dialog window wrapper and its Blueprint content widget.
  2. Add a body-host container that can swap between a message label and a caller-supplied custom widget.
  3. Add a footer host that renders cancel, secondary, and primary buttons in the required order.

- `src/ui/blueprint/alert_dialog/alert_dialog.blp`
  1. Define the Blueprint layout for the alert dialog shell.
  2. Include a body host container and a footer host container.
  3. Keep the shell generic so callers can supply their own body widgets.

- `src/ui/blueprint/mod.rs`
  1. Export the new `alert_dialog` module.
  2. Keep the existing Blueprint module exports unchanged.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Do not change the manage-connections widgets in this ticket unless a shared helper must be placed here for the alert dialog.
  2. If a shared helper is required, keep it limited to dialog-button or body-host plumbing that the alert dialog needs.

### Types, Classes, and Functions

#### Create

- `AkhAlertDialogContent` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: class / GTK subclass wrapper
  - Signature: `pub struct AkhAlertDialogContent(ObjectSubclass<...>)`
  - Visibility/export: public wrapper, crate-private methods
  - Inputs: none for construction; body and buttons are configured after creation
  - Output/return value: GTK widget wrapper for the dialog content shell
  - Behavior:
    - hosts the message label or custom body widget
    - hosts the footer button row
    - allows body replacement without recreating the shell
  - Errors/exceptions:
    - Must not throw
  - Usage:
    - used only by `AkhAlertDialog`

- `AkhAlertDialog` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: class / GTK wrapper
  - Signature: `pub struct AkhAlertDialog { ... }`
  - Visibility/export: crate-private wrapper with public-style builder methods used by the app
  - Inputs: title, message/body content, button labels, and button callbacks
  - Output/return value: reusable alert dialog window wrapper
  - Behavior:
    - owns the window shell
    - accepts plain Pango-markup messages or custom body widgets
    - manages cancel, primary, and secondary buttons
    - supports button removal and replacement
  - Errors/exceptions:
    - Must not throw
  - Usage:
    - used by future alert-style dialogs such as Cognos import warnings and missing-connection warnings

- `AlertButtonRole` in `src/ui/blueprint/alert_dialog/mod.rs`
  - Kind: enum
  - Signature: `enum AlertButtonRole { Cancel, Primary, Secondary }`
  - Visibility/export: crate-private unless a public export is needed by the implementation
  - Inputs: none
  - Output/return value: identifies one dialog button role
  - Behavior:
    - distinguishes the three footer button groups
  - Errors/exceptions:
    - Must not throw
  - Usage:
    - internal button bookkeeping

#### Update

- `AkhAlertDialog` builder methods in `src/ui/blueprint/alert_dialog/mod.rs`
  - Required methods:
    1. `with_title(...)`
    2. `with_message(...)`
    3. `with_body(...)`
    4. `with_cancel_button(...)`
    5. `with_primary_button(...)`
    6. `add_secondary_button(...)`
    7. `remove_cancel_button()`
    8. `remove_primary_button()`
    9. `remove_secondary_button(label_text: &str)`
    10. `cancel_button() -> Option<gtk::Button>`
    11. `primary_button() -> Option<gtk::Button>`
    12. `secondary_buttons() -> Vec<gtk::Button>`
  - Required changes:
    1. `with_message(...)` and `with_body(...)` must replace the current body content.
    2. Reassigning a button role must remove the old button and callback before installing the new one.
    3. Removing a button must also drop the stored callback/listener state.

### Tests

#### Create

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Test name: `constructs_alert_dialog_with_body_host_and_button_row`
  - Test type: unit
  - Setup:
    - Construct the dialog with a title and a message body.
    - Add cancel, primary, and multiple secondary buttons.
  - Action:
    - Inspect the dialog content and footer widgets.
  - Expect:
    - The body host exists.
    - The footer row exists.
    - The button ordering matches cancel / secondary / primary.
    - The primary button uses `suggested-action`.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - None, this is new behavior.

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Test name: `replaces_message_body_with_a_custom_body_widget`
  - Test type: unit
  - Setup:
    - Construct the dialog with a message body.
    - Build a custom GTK body widget.
  - Action:
    - Call `with_body(&widget)`.
  - Expect:
    - The body host now contains the custom widget instead of the message label.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - The dialog shell remains intact while the body content changes.

- Test file: `src/ui/blueprint/alert_dialog/mod.rs`
  - Test name: `removes_and_reassigns_buttons_without_leaking_callbacks`
  - Test type: unit
  - Setup:
    - Construct the dialog and add each button role with a distinct callback counter.
  - Action:
    - Remove each role once.
    - Re-add each role with new labels and counters.
    - Trigger the buttons that remain.
  - Expect:
    - Removing a missing button is a no-op.
    - Reassigning a role replaces the old button and callback.
    - The new callback fires, not the old one.
  - Mocks/fixtures:
    - Simple `Cell<usize>` counters in the test module
  - Existing behavior to preserve:
    - The dialog shell remains usable after buttons are removed and re-added.

## Implementation Instructions

1. Build the alert dialog as a reusable window wrapper with a Blueprint-backed content widget.
2. Implement the body host so `with_message(...)` and `with_body(...)` replace the current body content rather than appending.
3. Implement footer button management as role-based state with cancel, primary, and an ordered secondary button list.
4. Ensure the primary button gets `suggested-action`.
5. Ensure button removal clears the callback/listener state as well as the widget.
6. Ensure reassigning a role removes the old button and installs the new one.
7. Keep the dialog generic so future alert-style dialogs can reuse it without modification.

## Acceptance Criteria

- [ ] The dialog can show either a Pango-markup message or a caller-supplied custom body widget.
- [ ] The dialog can add, remove, and replace cancel, primary, and secondary footer buttons.
- [ ] The dialog exposes optional cancel and primary button refs and a list of secondary button refs.
- [ ] Removing a button that does not exist is a no-op.
- [ ] Reassigning a button role replaces the prior button and callback.

## Out of Scope

- Do not implement the Cognos import dialog yet.
- Do not implement the missing-connection dialog yet.
- Do not change any existing manage-connections widgets.
- Do not add new application-level behavior beyond the reusable alert dialog shell.
- Do not change the file chooser dialog used before Cognos import confirmation.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted alert dialog test suite:
   `cargo test ui::blueprint::alert_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
