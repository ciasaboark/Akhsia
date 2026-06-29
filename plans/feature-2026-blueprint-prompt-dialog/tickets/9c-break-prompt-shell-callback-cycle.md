# Ticket: Break prompt shell callback cycle

Depends on: `tickets/9b-remove-unsafe-prompt-shell-callbacks.md`

## Summary

The prompt shell content-change callback currently captures a strong `gtk::Window` clone, which creates a reference cycle between the window, the prompt widgets, and the callback closure. That avoids `unsafe`, but it can keep the prompt shell alive after the user closes it.

Change the callback to capture a `glib::WeakRef<gtk::Window>` instead of a strong `gtk::Window` clone. The callback must upgrade the weak reference before resizing and do nothing if the window has already been dropped. Preserve the existing resize behavior when the window is still alive.

## Current Behavior

`src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs` currently implements the content-change handler by capturing:

- a strong `gtk::Window` clone
- `Rc<RefCell<PromptBodyLayoutMode>>`

The strong window capture means the callback keeps the window alive. Because the window owns the widgets and the widgets own the callback, the prompt shell can leak after close.

## Desired Behavior

After this ticket:

- `attach_widget_content_change_handler()` must capture a weak reference to the prompt window
- the callback must upgrade the weak reference before resizing
- if the weak reference cannot be upgraded, the callback must return without doing anything
- the prompt shell must still resize correctly while it is alive
- the prompt shell must be droppable without being kept alive by its own widget callbacks

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  1. Update the content-change callback path to capture `glib::WeakRef<gtk::Window>` instead of a strong `gtk::Window` clone.
  2. Keep the existing `Rc<RefCell<PromptBodyLayoutMode>>` capture so the callback still knows whether compact or scrolling layout is active.
  3. Add or update a small private helper that upgrades the weak window reference and applies the existing resize logic only when the window still exists.
  4. Update or add a regression test that drops the shell after registering callbacks and verifies the window is not kept alive by the callback closure.

### Types, Classes, and Functions

#### Update

- `AkhPromptDialogShell::attach_widget_content_change_handler` in `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Kind: method
  - Current signature: `fn attach_widget_content_change_handler<T: PromptWidgetValidity>(&self, widget: &T)`
  - New signature: unchanged
  - Required changes:
    1. Replace the strong `gtk::Window` capture with `glib::WeakRef<gtk::Window>`.
    2. Upgrade the weak window inside the callback before resizing.
    3. Do nothing when the window no longer exists.
  - Behavior to preserve:
    - the prompt window still resizes when prompt widget content changes while the shell is alive.

- `AkhPromptDialogShell` in `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Kind: struct
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Keep the safe callback strategy introduced by `9b`.
    2. Remove any remaining strong-reference capture that would keep the shell alive after close.
    3. Preserve the existing public API and layout logic.
  - Behavior to preserve:
    - compact and scrolling prompt layouts continue to work.

### Tests

#### Update

- Test file: `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Existing test name: `run_report_button_tracks_single_widget_validity`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Keep the existing validity assertions unchanged.
    2. Confirm the callback refactor does not change button sensitivity behavior.
    3. Do not weaken the test.
  - Expect:
    - the Run Report button still tracks validity correctly.

- Test file: `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Existing test name: `run_report_button_requires_all_widgets_to_be_valid`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Keep the existing multi-widget validity assertions unchanged.
    2. Confirm the callback refactor does not change multi-widget behavior.
    3. Do not weaken the test.
  - Expect:
    - the Run Report button still stays disabled until every widget is valid.

#### Create

- Test file: `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Test name: `prompt_shell_drops_after_widget_callback_registration`
  - Test type: unit
  - Setup:
    - create a prompt shell
    - create a sample prompt widget
    - register the widget validity/content callbacks
  - Action:
    - drop the shell
    - verify the callback doesn't cause any issues
  - Expect:
    - the shell can be dropped without panicking
    - the callback handles the dropped window gracefully
  - Mocks/fixtures:
    - use the existing sample prompt helper(s) already defined in the module
  - Existing behavior to preserve:
    - the test must not change the widget validation behavior being exercised by the other shell tests

## Implementation Instructions

1. Update the prompt shell callback path so it uses a weak window reference instead of a strong one.
2. Keep the resize rules identical to the existing implementation for compact and scrolling layouts.
3. Add the regression test that proves dropping the shell no longer leaves the window alive through the callback closure.
4. Run the verification commands below.

## Acceptance Criteria

- [x] The prompt shell content-change callback no longer keeps the window alive with a strong reference.
- [x] The shell still resizes correctly while it exists.
- [x] Dropping the shell after callback registration does not cause panics or errors.

## Out of Scope

- Do not change prompt widget validation rules.
- Do not change prompt widget error strings.
- Do not change prompt dialog layout or styling.
- Do not change Run Report gating behavior.
- Do not change the safe callback conversion from `9b`.

# Verification

Run these checks after implementing this ticket:

1. Run the focused prompt-dialog tests:
   `cargo test prompt_dialog`
   - Expect the command to exit successfully.

2. Run the full build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
