# Ticket: Remove unsafe prompt shell callbacks

Depends on: None

## Summary

The prompt dialog shell currently stores a raw pointer to itself and uses `unsafe` inside the content-change callback that resizes the window. That callback path is unnecessary and creates a potential use-after-free hazard if the shell is dropped while a widget callback remains connected.

Replace the raw-pointer callback path with safe GTK/Rust ownership by capturing the shell’s cloned `gtk::Window` and the cloned `Rc<RefCell<PromptBodyLayoutMode>>` layout flag inside the callback. The callback must then call a safe resize helper that takes those captured values and applies the same resize rules the shell uses today. The shell must still resize whenever a prompt widget shows or hides inline error/help content, and whenever the active body layout changes.

## Current Behavior

`src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs` currently uses:

- `self_weak: Rc<RefCell<Option<*const Self>>>`
- `unsafe` pointer dereferencing inside `attach_widget_content_change_handler`
- `Drop` cleanup that clears the raw pointer

The current code works in the happy path, but it depends on raw pointer lifetime assumptions instead of safe Rust ownership.

## Desired Behavior

After this ticket:

- the prompt shell must not store a raw pointer to itself for content-change callbacks
- `attach_widget_content_change_handler` must not use `unsafe`
- content-change callbacks must still trigger the existing `reset_window_to_natural_size()` behavior
- the prompt shell must still resize correctly for:
  - compact layout
  - scrolling layout
  - any widget content change that affects height

The user-facing behavior must stay the same; only the unsafe callback mechanism should change.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  1. Remove the `self_weak: Rc<RefCell<Option<*const Self>>>` field and all raw-pointer setup in `load_prompt_widget()`.
  2. Add or update a private resize helper that takes `&gtk::Window` and `&Rc<RefCell<PromptBodyLayoutMode>>` and applies the same `set_default_size` / `queue_resize` behavior as the current `reset_window_to_natural_size()`.
  3. Rewrite `attach_widget_content_change_handler()` so it captures the cloned `gtk::Window` and cloned layout-mode `Rc<RefCell<...>>` and calls the safe resize helper without `unsafe`.
  4. Remove the `Drop` implementation if it only exists to clear the raw pointer and is no longer needed.

- `src/ui/blueprint/prompt_dialog/mod.rs`
  1. Leave the `PromptWidgetValidity` trait shape unchanged.
  2. Keep the `PromptWidgetWrapper::connect_content_changed()` forwarding behavior unchanged.
  3. Update only if a new safe callback helper needs to be re-exported for the shell.

### Types, Classes, and Functions

#### Update

- `AkhPromptDialogShell` in `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Kind: struct
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Remove the raw-pointer state used to support content-change callbacks.
    2. Keep `window`, `content`, `validity_state`, `variable_names`, `prompt_widgets`, and `body_layout_mode`.
    3. Preserve the existing public methods and their behavior.
  - Behavior to preserve:
    - `configure_prompt_layout()` still switches between compact and scrolling layouts.
    - `reset_window_to_natural_size()` still resets the window size based on the active layout.

- `AkhPromptDialogShell::attach_widget_content_change_handler` in `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Kind: method
  - Current signature: `fn attach_widget_content_change_handler<T: PromptWidgetValidity>(&self, widget: &T)`
  - New signature: unchanged
  - Required changes:
    1. Remove the `unsafe` raw-pointer access.
    2. Capture `self.window.clone()` and `self.body_layout_mode.clone()` in the closure instead of capturing `self`.
    3. Call the safe resize helper from the closure and keep the callback behavior limited to window resizing.
  - Behavior to preserve:
    - content changes still cause the window to resize.

- `AkhPromptDialogShell::load_prompt_widget` in `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Kind: method
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Remove the raw-pointer setup currently used only for content-change callbacks.
    2. Keep the widget creation, storage, and append behavior unchanged.
    3. Keep the call order so validity/content handlers are still connected before the widget is appended.
  - Behavior to preserve:
    - the correct widget type is still created for each prompt type.

- `Drop for AkhPromptDialogShell` in `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Kind: trait impl
  - Current signature: `impl Drop for AkhPromptDialogShell`
  - New signature: remove if no longer needed
  - Required changes:
    1. Remove the `self_weak` cleanup if the field is removed.
    2. Keep any other needed cleanup unchanged.
    3. Do not introduce new unsafe cleanup logic.
  - Behavior to preserve:
    - the shell should still be safely droppable while widgets exist.

### Tests

#### Update

- Test file: `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Existing test name: `prompt_dialog_shell_creates_successfully`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Keep the test verifying the shell can be constructed successfully.
    2. If needed, assert that the shell can still expose `prompt_content_box()` and `run_report_button()`.
    3. Do not introduce GTK-specific behavior changes beyond the callback safety refactor.
  - Expect:
    - the shell still constructs successfully after the unsafe code removal.

- Test file: `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Existing test name: `run_report_button_tracks_single_widget_validity`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Keep the existing validity assertions.
    2. Confirm the content-change callback still does not break the button state path.
    3. If needed, keep the widget append/update ordering unchanged.
  - Expect:
    - the prompt shell still reacts correctly to widget validity changes.

- Test file: `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs`
  - Existing test name: `run_report_button_requires_all_widgets_to_be_valid`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Keep the multi-widget validity gating assertions.
    2. Confirm the shell still accepts multiple widgets after the callback refactor.
    3. Do not weaken the test.
  - Expect:
    - the Run Report button remains disabled until all widgets are valid.

## Implementation Instructions

1. Update `AkhPromptDialogShell` to stop storing and clearing a raw pointer to itself.
2. Rewrite `attach_widget_content_change_handler()` so it captures the cloned `gtk::Window` and `body_layout_mode` values and no longer uses `unsafe`.
3. Preserve the current resize behavior by applying the same resize rules through a new safe helper or equivalent inline logic.
4. Keep the compact/scrolling layout logic unchanged.
5. Run the verification commands below after the code changes.

## Acceptance Criteria

- [x] The prompt shell no longer uses raw pointers or `unsafe` in the content-change callback path.
- [x] The prompt dialog still resizes when prompt widgets show or hide inline content that changes height.
- [x] The prompt dialog still works in both compact and scrolling layouts.

## Out of Scope

- Do not change prompt widget validation rules.
- Do not change prompt widget error messages.
- Do not change the Run Report gating logic.
- Do not change prompt dialog layout or styling.
- Do not change the prompt window titlebar or window sizing thresholds.

# Verification

Run these checks after implementing this ticket:

1. Run the focused prompt-dialog tests:
   `cargo test prompt_dialog`
   - Expect the command to exit successfully.

2. Run the full build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
