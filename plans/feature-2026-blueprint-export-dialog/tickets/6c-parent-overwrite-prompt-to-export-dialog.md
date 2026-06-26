# Ticket: Parent the overwrite prompt to the export dialog window

Depends on: `tickets/4b-add-export-overwrite-prompt.md`

## Summary

Fix the overwrite confirmation prompt so it is modal relative to the export dialog window instead of only being transient to the main application window. The overwrite prompt must stay above the export dialog while it is open, and the export dialog must not be able to obscure it.

This ticket covers the stacking and parenting relationship for the prompt window only. It does not change the overwrite prompt text, button labels, or confirmation behavior.

## Current Behavior

The overwrite confirmation prompt is created as a modal dialog, but it is parented to the main application window instead of the export dialog window. Because the export dialog is also transient to the main window, the overwrite prompt can slip behind the export dialog and become difficult or impossible to recover without switching applications.

## Desired Behavior

When the export flow needs to ask about overwriting an existing file:

1. The overwrite prompt must be transient for the export dialog window, not just the main application window.
2. The overwrite prompt must remain modal while it is open.
3. The overwrite prompt must stay above the export dialog in the window stack.
4. The export dialog must not be able to cover the overwrite prompt while the prompt is active.
5. The existing overwrite confirmation callback behavior must remain unchanged.

If the export dialog is already hidden or closed when the overwrite prompt would be shown, the implementation must not panic. It should fall back to the safest available parent window or otherwise avoid showing an unparented prompt.

## Implementation Inventory

### Files to Change

- `src/export/dialog.rs`
  1. Change the overwrite prompt helper so it receives the export dialog window, not just the main application window, as its primary transient parent.
  2. Keep the prompt modal and transient when shown.
  3. Preserve the existing overwrite confirmation button behavior and message text.

- `src/export/dialog.rs` tests
  1. Add a test that verifies the overwrite prompt is transient for the export dialog window.
  2. Add a test that verifies the overwrite prompt remains modal.
  3. Add a test that verifies the existing confirm/cancel behavior is unchanged.

### Types, Classes, and Functions

#### Update

- `show_export_overwrite_prompt` in `src/export/dialog.rs`
  - Kind: function
  - Current signature: `fn show_export_overwrite_prompt(parent: &gtk::ApplicationWindow, target_path: &Path, on_confirm: impl Fn() + 'static)`
  - New signature: extend or overload so the export dialog window is used as the transient parent
  - Required changes:
    1. Present the prompt relative to the export dialog window instead of the main application window.
    2. Keep the prompt modal.
    3. Preserve the existing prompt text and confirmation callback behavior.

- `build_export_overwrite_prompt` in `src/export/dialog.rs`
  - Kind: function
  - Current signature: `fn build_export_overwrite_prompt(target_path: &Path, on_confirm: impl Fn() + 'static) -> AkhAlertDialog`
  - New signature: unchanged unless needed for tests
  - Required changes:
    1. Keep constructing the same overwrite prompt content.
    2. Do not change the button labels or action semantics.

### Tests

#### Create

- Test file: `src/export/dialog.rs`
  - Test name: `overwrite prompt is transient for the export dialog window`
  - Test type: unit
  - Setup:
    - Create both a main window and an export dialog window.
    - Build the overwrite prompt through the export flow helper.
  - Action:
    - Show the prompt using the export dialog as the parent.
  - Expect:
    - The prompt window’s transient parent is the export dialog window.
  - Mocks/fixtures:
    - None, unless a helper is needed to inspect the transient parent in tests.
  - Existing behavior to preserve:
    - The prompt still shows the same overwrite message and buttons.

- Test file: `src/export/dialog.rs`
  - Test name: `overwrite prompt remains modal while open`
  - Test type: unit
  - Setup:
    - Create the overwrite prompt dialog.
  - Action:
    - Present the prompt and inspect its modal state.
  - Expect:
    - The prompt is modal.
  - Mocks/fixtures:
    - None.
  - Existing behavior to preserve:
    - The prompt still behaves as a confirmation dialog.

- Test file: `src/export/dialog.rs`
  - Test name: `overwrite prompt confirm and cancel behavior are unchanged`
  - Test type: unit
  - Setup:
    - Create the overwrite prompt dialog with a test callback.
  - Action:
    - Trigger the confirm and cancel actions.
  - Expect:
    - Confirm still invokes the callback.
    - Cancel still dismisses the prompt without invoking the confirm callback.
  - Mocks/fixtures:
    - A small callback counter or similar test hook.
  - Existing behavior to preserve:
    - The prompt text and button labels remain unchanged.

## Implementation Instructions

1. Update the overwrite prompt flow so the prompt is transient for the export dialog window instead of only the main application window.
2. Keep the prompt modal while it is displayed.
3. Preserve the existing callback and button behavior.
4. Add tests that prove the prompt is attached to the correct parent and still behaves as a confirmation dialog.

## Acceptance Criteria

- [ ] The overwrite prompt stays above the export dialog while it is open.
- [ ] The export dialog cannot obscure the overwrite prompt.
- [ ] The overwrite prompt remains modal.
- [ ] Confirm and cancel behavior remain unchanged.

## Out of Scope

- Do not change the overwrite prompt copy.
- Do not change the export validation rules.
- Do not change the reveal checkbox behavior.
- Do not change the export spinner behavior.
- Do not redesign the overwrite dialog layout.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted export dialog tests:
   `cargo test export_dialog`
   - Expect the overwrite-parenting tests to pass and the command to exit successfully.

2. Run the full project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
