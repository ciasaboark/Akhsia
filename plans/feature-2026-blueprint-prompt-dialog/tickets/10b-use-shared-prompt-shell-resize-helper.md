# Ticket: Use the shared prompt shell resize helper

Depends on: None

## Summary

The prompt dialog shell already has a helper that knows how to resize the window for the current body layout mode, but the content-change callback still duplicates the resize logic inline. Consolidate that behavior so both layout modes use the same resize path, and add a regression test that exercises the helper from the content-change callback in both compact and scrolling layouts.

This is a shell-only cleanup. Do not change widget validation, value collection, or the prompt dialog layout structure.

## Current Behavior

In `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`, the content-change callback currently duplicates resize logic inline:

- if the shell is in scrolling mode, it sets the default width and height
- otherwise it resets the window to its natural size
- it then queues a resize

There is already a helper named `upgrade_weak_window_and_resize()` that performs the same resize choice from a weak window reference, but it is not used by the content-change path.

The review called out the resize logic as potentially unreliable across layout modes because the shell currently maintains two separate copies of the same behavior.

## Desired Behavior

After this ticket:

- the shell must have exactly one shared resize helper for prompt content changes
- `attach_widget_content_change_handler()` must call that helper instead of repeating the resize logic inline
- the helper must handle both compact and scrolling body layouts
- the helper must continue to use a weak window reference so it does not keep the dialog alive
- the existing prompt body layout behavior must remain unchanged

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  1. Replace the inline resize logic in `attach_widget_content_change_handler()` with a call to the existing shared resize helper.
  2. Keep the helper’s compact-mode and scrolling-mode branches exactly aligned with `reset_window_to_natural_size()`.
  3. Remove any now-unused resize duplication if it becomes dead code.

### Types, Classes, and Functions

#### Update

- `AkhPromptDialogShell` in `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Kind: struct + inherent methods
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Update `attach_widget_content_change_handler()` to call the shared resize helper instead of duplicating the resize branch.
    2. Keep `reset_window_to_natural_size()` behavior unchanged.
    3. Keep the weak-window capture so the callback does not keep the window alive.
  - Behavior to preserve:
    - compact mode still resets to natural size
    - scrolling mode still uses the capped width/height
    - content-change notifications still trigger a resize request

- `upgrade_weak_window_and_resize()` in `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Kind: private helper function
  - Current signature: `fn upgrade_weak_window_and_resize(weak_window: &glib::WeakRef<gtk::Window>, body_layout_mode: &Rc<RefCell<PromptBodyLayoutMode>>)`
  - New signature: unchanged
  - Required changes:
    1. Use this helper from `attach_widget_content_change_handler()`.
    2. Keep the helper’s layout-specific resize behavior aligned with the shell’s natural-size reset logic.
    3. Remove any unused duplicate logic if it becomes redundant.
  - Behavior to preserve:
    - no strong reference cycle
    - no raw-pointer usage

### Tests

#### Update

- Test file: `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Existing test name: `prompt_shell_drops_after_widget_callback_registration`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Keep the regression test that proves the content-change callback does not add a strong window reference.
    2. Add an assertion path that exercises the helper through the callback in compact layout.
    3. Add an assertion path that exercises the helper through the callback in scrolling layout.
  - Expect:
    - the shell still registers content-change callbacks successfully
    - the callback path still resizes without introducing a strong reference cycle

## Implementation Instructions

1. Update `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`.
2. Replace the inline resize branch inside `attach_widget_content_change_handler()` with a call to the shared helper.
3. Make sure the helper still handles both compact and scrolling layouts correctly.
4. Extend or update the shell regression test so it proves the callback path still works in both layout modes.
5. Do not change widget loading, value collection, or the prompt widget validity logic.

## Acceptance Criteria

- [x] The prompt shell uses one shared resize path for content-change notifications.
- [x] The resize path still behaves correctly in both compact and scrolling body layouts.
- [x] The content-change callback still does not keep the prompt window alive.

## Out of Scope

- Do not change widget validation rules.
- Do not change prompt widget value collection.
- Do not change the prompt dialog layout structure.
- Do not change the prompt shell close/dismiss behavior.
- Do not add new prompt widget types.

# Verification

Run these checks after implementing this ticket:

1. Run the focused prompt-dialog tests:
   `cargo test prompt_dialog`
   - Expect the command to exit successfully.

2. Run the full build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
