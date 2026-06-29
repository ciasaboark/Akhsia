# Plan review

Status: PASS

Branch: feature/2026-blueprint-prompt-dialog
Base: main
Plan: plans/feature-2026-blueprint-prompt-dialog/

## Summary

The implementation implements a Blueprint-backed prompt dialog system with 6 widget types and a reusable shell. All tests pass and the build succeeds. The critical blocking issues identified in the previous review have been fixed:

1. **Recursive trait method calls** - Fixed by renaming widget methods to use `raw_value()`, `connect_validity_changed_listener()`, and `connect_content_changed_listener()` instead of the conflicting trait method names.
2. **Unsafe raw pointer usage** - Fixed by using `glib::WeakRef` for the window reference in content change callbacks.

The code is now safe and will not cause stack overflow or use-after-free at runtime.

## Commands run

- `cargo build` — Build succeeded with 340 warnings (mostly unused imports)
- `cargo test` — All 804 tests passed
- `cargo test prompt` — All 97 prompt-related tests passed
- `cargo test prompt_dialog_shell` — All 4 prompt dialog shell tests passed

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
- Shell can be dropped after callback registration without panicking (ticket 9c regression test passes)

## Blocking findings

None.

## Non-blocking findings

### Medium: Inconsistent error messages for time validation

Location: `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:417-428`

Note:
The error messages for time validation are inconsistent:
- 12-hour format: "Time hour must be between 1 and 12."
- 24-hour format: "Time hour must be between 0 and 23."
- Minutes/seconds: "Time minute must be between 0 and 59." / "Time second must be between 0 and 59."

This is correct behavior (12-hour vs 24-hour formats), but the error messages could be more consistent in format.

### Medium: Dead code in time format parsing

Location: `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:434-436`

Note:
The `format_time` function has a fallback that uses `unwrap_or_else` with a hardcoded format. If the format parsing fails, it will panic with "the built-in time format should be valid". This is defensive programming but the panic message is misleading since the format was provided by the caller.

### Low: Missing documentation for public methods

Location: Multiple widget files

Note:
Many public methods lack documentation comments. For example, `from_config`, `from_prompt`, `widget()`, `content()`, `set_text()`, `emit_*` methods, etc. should all have godoc-style comments explaining their purpose and usage.

### Low: Unused imports

Location: Various files

Note:
The build shows 340 warnings, mostly unused imports. While not blocking, these should be cleaned up for code quality.

## Notes

This review covers the feature/2026-blueprint-prompt-dialog branch which implements a new Blueprint-backed prompt dialog system. The implementation includes:

* 6 prompt widget types (string, number, date, time, date-time, predefined values)
* A reusable prompt dialog shell with adaptive layout (compact vs scrolling)
* Integration with the runtime prompt flow

### Critical blocking issues (FIXED)

1. **Recursive trait method calls**: All widget types have `PromptWidgetValidity` trait implementations where `value()`, `connect_validity_changed()`, and `connect_content_changed()` now call distinct widget methods (`raw_value()`, `connect_validity_changed_listener()`, `connect_content_changed_listener()`) instead of recursing.

2. **Content change handler resize logic**: The resize logic now uses `glib::WeakRef<gtk::Window>` to avoid keeping the window alive after the shell is closed.

### Non-blocking issues

* Inconsistent error message formatting for time validation
* Dead code in time format parsing with misleading panic messages
* Missing documentation for public methods
* Unused imports (340 warnings)

### Test coverage

All 804 unit tests pass, including 97 prompt-related tests. The critical bugs were fixed in tickets 9a, 9b, and 9c, which are now complete and verified.

The implementation appears to accomplish the plan's intended behavior from a functional perspective, and the code will run correctly without stack overflow or memory leaks.

## Final verdict

**PASS** - All critical blocking issues have been fixed:

1. **Recursive trait method calls** - Fixed by renaming widget methods to avoid naming conflicts with trait methods.
2. **Content change handler uses safe weak references** - Fixed by using `glib::WeakRef` instead of raw pointers.

Tests pass and the build succeeds. The implementation is ready for merge.
