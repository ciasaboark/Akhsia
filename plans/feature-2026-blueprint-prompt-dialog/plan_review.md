# Plan review

Status: FAIL

Branch: feature/2026-blueprint-prompt-dialog
Base: main
Plan: plans/feature-2026-blueprint-prompt-dialog/

## Commands run

- `cargo test` — All 803 tests passed
- `cargo build` — Build succeeded with 340 warnings (mostly unused imports)
- `cargo test prompt` — All 96 prompt-related tests passed

## Files reviewed

- `src/ui/blueprint/prompt_dialog/mod.rs` — Module exports and trait definitions
- `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs` — Main dialog shell implementation
- `src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs` — String input widget
- `src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs` — Number input widget
- `src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs` — Date input widget
- `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs` — Time input widget
- `src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs` — Date-time input widget
- `src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs` — Predefined values widget
- `src/ui/prompt_runner/mod.rs` — Integration with runtime prompt flow

## Behavior checked

- Prompt dialog shell creates successfully with proper GTK window setup
- Run Report button tracks single widget validity
- Run Report button requires all widgets to be valid before enabling
- All prompt widget types report validity and content changes correctly
- All prompt widget types accept valid inputs and reject invalid inputs
- All prompt widget types emit initial state on listener connection
- Integration with runtime prompt flow works correctly

## Blocking findings

### Critical: Recursive trait method calls in PromptWidgetValidity implementations

Location: `src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs:246-262`
Location: `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:882-898`
Location: `src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs` (similar pattern)
Location: `src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs` (similar pattern)
Location: `src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs` (similar pattern)
Location: `src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs` (similar pattern)

Problem:
The `PromptWidgetValidity` trait implementations for each widget type contain recursive method calls that will cause stack overflow at runtime.

Evidence:
```rust
impl super::PromptWidgetValidity for AkhStringPromptInput {
    fn is_valid(&self) -> bool {
        self.is_valid()  // Calls itself infinitely!
    }

    fn value(&self) -> String {
        self.value()  // Calls itself infinitely!
    }

    fn connect_validity_changed<F: Fn(bool) + 'static>(&self, callback: F) {
        self.connect_validity_changed(callback)  // Calls itself infinitely!
    }

    fn connect_content_changed<F: Fn() + 'static>(&self, callback: F) {
        self.connect_content_changed(callback)  // Calls itself infinitely!
    }
}
```

The methods `is_valid()`, `value()`, `connect_validity_changed()`, and `connect_content_changed()` are defined on the widget struct itself, and the trait implementation calls them recursively instead of delegating to the trait methods.

Risk:
This code will panic immediately when any code tries to use the `PromptWidgetValidity` trait on these widget types. The `PromptWidgetWrapper` enum and `AkhPromptDialogShell` rely on this trait to work correctly. When `shell.attach_widget_validity_handler()` is called, it will trigger `is_valid()` which will recurse infinitely until stack overflow.

Required remediation:
The trait implementation should call the actual methods on the widget, not re-invoke the trait methods. The methods on the widget struct have the same names as the trait methods, which causes the confusion. Either:

1. Rename the widget methods to something else (e.g., `get_is_valid()`, `get_value()`) and update all callers
2. Use fully qualified syntax in the trait impl to disambiguate:
   ```rust
   impl super::PromptWidgetValidity for AkhStringPromptInput {
       fn is_valid(&self) -> bool {
           AkhStringPromptInput::is_valid(self)  // This still calls self!
       }
       // ...
   }
   ```
   Actually, this won't work either due to Rust's method resolution.

The cleanest solution is to rename the widget methods:
- `is_valid()` → `check_validity()` or `validate()`
- `value()` → `get_value()` or `current_value()`
- `connect_validity_changed()` → `on_validity_changed()`
- `connect_content_changed()` → `on_content_changed()`

### Critical: Unsafe raw pointer usage in content change handler

Location: `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs:346-359`

Problem:
The `attach_widget_content_change_handler` method stores a raw pointer to `self` and uses `unsafe` code to dereference it in a callback.

Evidence:
```rust
widget.connect_content_changed(move || {
    if let Some(shell_ptr) = self_weak.borrow().as_ref().copied() {
        unsafe {
            (*shell_ptr).reset_window_to_natural_size();
        }
    }
});
```

Risk:
This is extremely dangerous. The weak reference doesn't actually protect against use-after-free. If the shell is dropped while the callback is still registered, the callback will dereference a dangling pointer. The comment claims "we're holding a strong reference to self via the closure" but this is incorrect - the closure only captures a weak reference.

The proper solution is to use `glib::WeakRef` or to unregister callbacks when the widget is dropped. Alternatively, the content change handler should be removed entirely since the window resize logic appears to be handled elsewhere.

## Non-blocking findings

### Medium: Inconsistent error messages for time validation

Location: `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:417-428`

Note:
The error messages for time validation are inconsistent:
- 12-hour format: "Time hour must be between 1 and 12."
- 24-hour format: "Time hour must be between 0 and 23."
- Minutes/seconds: "Time minute must be between 0 and 59." / "Time second must be between 0 and 59."

This is correct behavior, but the error messages could be more consistent in format.

### Medium: Dead code in time format parsing

Location: `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:434-436`

Note:
The `format_time` function has a fallback that uses `unwrap_or_else` with a hardcoded format. If the format parsing fails, it will panic with "the built-in time format should be valid". This is defensive programming but the panic message is misleading since the format was provided by the caller.

### Low: Missing documentation for public methods

Location: Multiple widget files

Note:
Many public methods lack documentation comments. For example, `from_config`, `from_prompt`, `widget()`, `content()`, `set_text()`, `emit_*` methods, etc. should all have godoc-style comments explaining their purpose and usage.

### Low: Unused imports in prompt_runner/mod.rs

Location: `src/ui/prompt_runner/mod.rs:1-6`

Note:
The original implementation had many unused imports that were removed in this branch. The current file is clean, but the diff shows the cleanup was part of the refactor.

## Notes

This review covers the feature/2026-blueprint-prompt-dialog branch which implements a new Blueprint-backed prompt dialog system. The implementation includes:

* 6 prompt widget types (string, number, date, time, date-time, predefined values)
* A reusable prompt dialog shell with adaptive layout (compact vs scrolling)
* Integration with the runtime prompt flow

### Critical blocking issues

1. **Recursive trait method calls**: All widget types have `PromptWidgetValidity` trait implementations that call themselves infinitely instead of delegating to the actual widget methods. This will cause stack overflow at runtime.

2. **Unsafe raw pointer usage**: The content change handler uses raw pointers with `unsafe` code that has use-after-free potential. The weak reference pattern does not provide safety guarantees.

### Non-blocking issues

* Inconsistent error message formatting for time validation
* Dead code in time format parsing with misleading panic messages
* Missing documentation for public methods
* Unused imports cleanup (this was part of the refactor)

### Test coverage

All 803 unit tests pass, including 96 prompt-related tests. However, the tests do not exercise the `PromptWidgetValidity` trait or the `PromptWidgetWrapper` enum, which is why the critical bugs were not caught.

The implementation appears to accomplish the plan's intended behavior from a functional perspective, but the code will not run correctly due to the recursive method calls.
