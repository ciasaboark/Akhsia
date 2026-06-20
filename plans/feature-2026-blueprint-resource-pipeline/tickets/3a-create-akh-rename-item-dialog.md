# Ticket: Create the reusable AkhRenameItemDialog widget

Depends on: `tickets/2d-convert-manage-connections-error-dialog.md`

## Summary

Add a reusable Blueprint-backed rename dialog widget named `AkhRenameItemDialog` under `src/ui/blueprint/rename_item_dialog/`. This dialog should handle only the generic rename UI shell: optional subtitle, optional description, one text entry prefilled with the current name, and the Cancel/Rename footer buttons.

The public API should use a fluent builder pattern so callers can chain callback hooks like `on_cancel(...)` and `on_rename(...)` before presenting the dialog.

This ticket should not implement duplicate-name validation or any query-specific behavior. The dialog should only collect a replacement name and return it to the caller.

## Current Behavior

`show_rename_query_dialog(...)` in `src/ui/report_editor/query_tab.rs` still builds its own GTK window manually.

That helper currently owns the entry field, validation label, and footer buttons, and it also mixes in duplicate-name handling concerns from the query editor flow.

## Desired Behavior

Create a reusable Blueprint-backed dialog wrapper that can be used for rename flows in later tickets.

Required behavior:

- The dialog title must be configurable and used as the window title.
- The dialog must support an optional subtitle shown above the entry field.
- The dialog must support an optional description shown below the subtitle and above the entry field.
- The dialog must show one text entry prefilled with the current name.
- The dialog must select all text in the entry when shown.
- The dialog must show a `Cancel` button and a primary `Rename` button.
- The dialog must expose fluent callback setters for cancel and rename actions.
- Pressing `Enter` in the entry must activate the same rename action as clicking the `Rename` button.
- Clicking `Cancel` must close the dialog without returning a value.
- Clicking `Rename` must return the current entry text to the caller and then close the dialog.
- The dialog must not validate duplicate names or enforce any query-specific rules.

Do not route the query rename flow through this widget yet if doing so would require query-specific validation changes. That routing should happen in a follow-up ticket that can wire the caller to this generic dialog.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/rename_item_dialog/mod.rs`
  1. Create a reusable `AkhRenameItemDialog` wrapper around a Blueprint-backed rename window.
  2. Support configurable title, optional subtitle, optional description, current-name prefill, and the Cancel/Rename footer buttons.
  3. Expose the submitted rename text to the caller through a callback or equivalent dialog result hook.

- `src/ui/blueprint/rename_item_dialog/rename_item_dialog.blp`
  1. Define the Blueprint layout for the rename dialog body and footer.
  2. Include an optional subtitle and optional description above the entry field.
  3. Include the text entry and the Cancel/Rename button row.

- `src/ui/blueprint/mod.rs`
  1. Export the new `rename_item_dialog` module from the Blueprint widget namespace.

### Types, Classes, and Functions

#### Create

- `AkhRenameItemDialog` in `src/ui/blueprint/rename_item_dialog/mod.rs`
  - Kind: struct
  - Visibility/export: `pub(crate)` or narrower, matching the existing Blueprint dialog module pattern
  - Inputs: window title, optional subtitle, optional description, current name, and completion callback
  - Output/return value: owns the dialog window and invokes the callback with the accepted text
  - Behavior:
    - prefill the entry with the current name
    - select all entry text after the dialog is shown
    - close on cancel without callback
    - close on rename after callback
    - expose fluent `on_cancel(...)` and `on_rename(...)` methods that return `Self`
  - Errors/exceptions:
    - Must not throw
  - Usage:
    - to be wired into query rename in a later ticket

- The Blueprint template class for the dialog in `src/ui/blueprint/rename_item_dialog/rename_item_dialog.blp`
  - Kind: template/layout
  - Behavior:
    - render optional subtitle and description
    - render a single text entry
    - render Cancel and Rename footer buttons

#### Update

- `src/ui/blueprint/mod.rs`
  - Kind: module export
  - Required changes:
    1. Add the rename dialog module to the Blueprint widget namespace.
  - Behavior to preserve:
    - existing Blueprint dialog exports remain unchanged

### Tests

#### Create

- Test file: `src/ui/blueprint/rename_item_dialog/mod.rs`
  - Test name: `constructs_rename_dialog_with_current_name_and_selects_all_text`
  - Test type: unit
  - Setup:
    - initialize GTK through `#[gtk::test]`
    - construct the dialog with a sample title, subtitle, description, and current name
  - Action:
    - instantiate the dialog
    - inspect the entry state after the widget is realized
  - Expect:
    - the entry contains the provided current name
    - the dialog exposes the subtitle and description when provided
    - the entry selection covers the full current name
  - Mocks/fixtures:
    - none
  - Existing behavior to preserve:
    - no duplicate-name validation is introduced by this widget

## Implementation Instructions

1. Create a new Blueprint-backed dialog module under `src/ui/blueprint/rename_item_dialog/`.
2. Keep the widget reusable and generic: title, optional subtitle, optional description, current name, and footer callbacks only.
3. Use a single text entry, prefilled with the current name, and select all text when the dialog is shown.
4. Provide fluent `on_cancel(...)` and `on_rename(...)` builder methods so callers can wire the footer actions before showing the dialog.
5. Wire the Cancel and Rename buttons so Cancel closes the dialog and Rename returns the entry text to the caller.
6. Do not change `src/ui/report_editor/query_tab.rs` yet unless the new widget requires a tiny compile fix that is directly part of this dialog module.

## Acceptance Criteria

- [ ] `AkhRenameItemDialog` exists under `src/ui/blueprint/rename_item_dialog/`.
- [ ] The dialog shows an optional subtitle, optional description, a prefilled entry, and Cancel/Rename buttons.
- [ ] The entry text is selected when the dialog is shown.
- [ ] Clicking `Rename` returns the typed name to the caller.
- [ ] Clicking `Cancel` closes the dialog without returning a rename result.

## Out of Scope

- Do not add duplicate-name validation.
- Do not route query rename through this dialog yet.
- Do not change the query-tab rename flow beyond what is needed to keep this widget self-contained.
- Do not convert any other dialogs in this ticket.
- Do not move legacy widgets out of their existing directories.

# Verification

Run these checks after implementing this ticket:

1. Run the Blueprint dialog module tests, if any exist:
   `cargo test ui::blueprint::rename_item_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the shared Blueprint widget tests:
   `cargo test ui::blueprint -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
