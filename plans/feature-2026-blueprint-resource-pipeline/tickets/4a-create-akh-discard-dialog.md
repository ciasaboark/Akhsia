# Ticket: Create the reusable AkhDiscardDialog widget

Depends on: `tickets/3b-wire-query-rename-dialog.md`

## Summary

Add a reusable Blueprint-backed discard dialog widget named `AkhDiscardDialog` under `src/ui/blueprint/discard_dialog/`. This widget should provide the common shell used by the app's unsaved-changes prompts: title, optional subtitle, optional description, optional extra body content, and configurable footer actions for cancel/discard/save flows.

This ticket should only create the reusable dialog shell. It should not rewire any existing discard prompts yet.

## Current Behavior

The app currently builds its discard and dirty-state windows manually in `src/ui/new_report_dialog.rs` and `src/app.rs`.

Those call sites duplicate the same modal window shell patterns and only differ in the body text, optional report list content, and which confirmation buttons they expose.

## Desired Behavior

Create a reusable Blueprint-backed dialog wrapper that can be used for all current unsaved-changes prompts.

Required behavior:

- The dialog title must be configurable and used as the window title.
- The dialog must support an optional subtitle shown above the main body text.
- The dialog must support an optional description shown below the subtitle.
- The dialog must support one primary message body.
- The dialog must support an optional extra content area for embedded widgets, such as a list of report titles.
- The dialog must show a `Cancel` button.
- The dialog must support a destructive discard action button with a configurable label, such as `Discard Changes` or `Discard All`.
- The dialog must support an optional save action button with a configurable label, such as `Save Changes` or `Save All`.
- The public API must use a fluent builder pattern so callers can chain callbacks like `on_cancel(...)`, `on_discard(...)`, and `on_save(...)` before presenting the dialog.
- Pressing `Escape` must trigger the same cancel behavior as clicking the `Cancel` button.
- The Escape behavior must be factored into a small internal helper so unit tests can call it directly instead of synthesizing a keyboard event.
- Clicking `Cancel` must close the dialog without invoking the discard or save callbacks.
- Clicking the discard button must invoke the discard callback, if provided, and then close the dialog.
- Clicking the save button must invoke the save callback, if provided, and then close the dialog.
- The dialog must be reusable without hard-coding any report-editor or application-level close logic.

Do not rewire the existing discard prompts yet. That should happen in follow-up tickets after this widget exists.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/discard_dialog/mod.rs`
  1. Create a reusable `AkhDiscardDialog` wrapper around a Blueprint-backed discard window.
  2. Support configurable title, optional subtitle, optional description, optional extra content, and configurable footer action labels.
  3. Factor the Escape handling into a small internal helper that the unit tests can call directly.
  4. Expose fluent `on_cancel(...)`, `on_discard(...)`, and `on_save(...)` builder methods that return `Self`.

- `src/ui/blueprint/discard_dialog/discard_dialog.blp`
  1. Define the Blueprint layout for the discard dialog body and footer.
  2. Include optional subtitle and description rows above the main message body.
  3. Include a placeholder container for optional extra content and a footer row with Cancel, Discard, and optional Save buttons.

- `src/ui/blueprint/mod.rs`
  1. Export the new `discard_dialog` module from the Blueprint widget namespace.

### Types, Classes, and Functions

#### Create

- `AkhDiscardDialog` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: struct
  - Visibility/export: `pub(crate)` or narrower, matching the existing Blueprint dialog module pattern
  - Inputs: window title, optional subtitle, optional description, main message body, optional extra content widget, and callback hooks for cancel/discard/save
  - Output/return value: owns the dialog window and invokes the appropriate callback for the selected action
  - Behavior:
    - show the body text and optional extra content
    - treat `Escape` as cancel
    - factor Escape handling into a helper that the unit tests can call directly
    - close on cancel without invoking discard/save callbacks
    - invoke the discard or save callback before closing
    - expose fluent `on_cancel(...)`, `on_discard(...)`, and `on_save(...)` methods that return `Self`
  - Errors/exceptions:
    - Must not throw
  - Usage:
    - to be wired into the existing unsaved-changes prompts in follow-up tickets

- The Blueprint template class for the dialog in `src/ui/blueprint/discard_dialog/discard_dialog.blp`
  - Kind: template/layout
  - Behavior:
    - render optional subtitle and description
    - render the primary body text
    - render an optional extra-content container
    - render Cancel, Discard, and optional Save footer buttons

#### Update

- `src/ui/blueprint/mod.rs`
  - Kind: module export
  - Required changes:
    1. Add the discard dialog module to the Blueprint widget namespace.
  - Behavior to preserve:
    - existing Blueprint dialog exports remain unchanged

### Tests

#### Create

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Test name: `constructs_discard_dialog_with_extra_content_and_footer_actions`
  - Test type: unit
  - Setup:
    - initialize GTK through `#[gtk::test]`
    - construct the dialog with a sample title, subtitle, description, body text, and a simple extra-content widget such as a label or list box
  - Action:
    - instantiate the dialog
    - inspect the visible body state and footer labels
  - Expect:
    - the dialog shows the provided title, subtitle, description, and body text
    - the extra content widget is attached to the dialog
    - the cancel/discard/save footer labels are wired from the builder
  - Mocks/fixtures:
    - none
  - Existing behavior to preserve:
    - the dialog remains generic and does not include caller-specific unsaved-changes logic

#### Create

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Test name: `escape_helper_routes_to_cancel_when_enabled`
  - Test type: unit
  - Setup:
    - initialize GTK through `#[gtk::test]`
    - construct `AkhDiscardDialog` with a cancel callback that flips a boolean or cell
    - enable Escape closing on the dialog
  - Action:
    - call the dialog's internal Escape-handling helper directly with the Escape key state instead of synthesizing a keyboard event
  - Expect:
    - the cancel callback runs
    - the helper reports that Escape was handled by the cancel path
    - the dialog remains generic and does not need a real event dispatch to prove the behavior
  - Mocks/fixtures:
    - none
  - Existing behavior to preserve:
    - the dialog still closes through the Cancel button path

## Implementation Instructions

1. Create a new Blueprint-backed dialog module under `src/ui/blueprint/discard_dialog/`.
2. Keep the widget generic: title, optional subtitle, optional description, main body text, optional extra content, and footer callbacks only.
3. Make the footer action labels configurable so later call sites can use `Discard Changes`, `Discard All`, `Save Changes`, or `Save All`.
4. Factor Escape handling into a direct helper that the unit tests can call instead of synthesizing a keyboard event.
5. Use a fluent builder API for the callbacks so callers can wire the actions before presenting the dialog.
6. Do not rewire any existing discard prompts in this ticket.

## Acceptance Criteria

- [ ] `AkhDiscardDialog` exists under `src/ui/blueprint/discard_dialog/`.
- [ ] The dialog shows an optional subtitle, optional description, a main body message, optional extra content, and a Cancel/Discard footer with an optional Save button.
- [ ] The dialog exposes fluent cancel/discard/save callback setters.
- [ ] Pressing `Escape` triggers the same cancel path as clicking `Cancel`.
- [ ] Unit tests verify the Escape path by calling the dialog's internal helper directly instead of synthesizing a keyboard event.
- [ ] Clicking the configured buttons invokes the matching callbacks and closes the dialog.

## Out of Scope

- Do not rewire any existing unsaved-changes prompts in this ticket.
- Do not add caller-specific close logic to the reusable widget.
- Do not convert any other dialogs in this ticket.
- Do not move legacy widgets out of their existing directories.

# Verification

Run these checks after implementing this ticket:

1. Run the Blueprint dialog module tests, if any exist:
   `cargo test ui::blueprint::discard_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the shared Blueprint widget tests:
   `cargo test ui::blueprint -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
