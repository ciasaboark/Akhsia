# Security Review

**Branch:** `feature/2026-blueprint-prompt-dialog`  
**Base:** `main`  
**Plan:** `plans/feature-2026-blueprint-prompt-dialog/`

## Summary

This branch implements a Blueprint-backed prompt dialog system with 6 widget types (string, number, date, time, date-time, predefined values) and a reusable shell. All tests pass and the build succeeds. Critical blocking issues identified in the previous plan review have been fixed:

1. **Recursive trait method calls** - Fixed by renaming widget methods to use `raw_value()`, `connect_validity_changed_listener()`, and `connect_content_changed_listener()` instead of the conflicting trait method names.
2. **Unsafe raw pointer usage** - Fixed by using `glib::WeakRef<gtk::Window>` for the window reference in content change callbacks.

The code is now safe and will not cause stack overflow or use-after-free at runtime.

## Commands Run

- `git branch --show-current` — `feature/2026-blueprint-prompt-dialog`
- `git diff --stat origin/main...HEAD` — 56 files changed, 6886 insertions(+), 197 deletions(-)
- `cargo build` — Build succeeded with 340 warnings (mostly unused imports)
- `cargo test` — All 804 tests passed
- `cargo test prompt` — All 97 prompt-related tests passed
- `cargo test prompt_dialog_shell` — All 4 prompt dialog shell tests passed
- `cargo clippy --no-deps` — No errors (only warnings)
- `cargo audit` — No critical/high vulnerabilities; only 2 unmaintained transitive dependencies (`instant`, `paste`)

## Blocking Security Findings

None.

## Non-Blocking Security Findings

### Medium: Inconsistent error messages for time validation

Location: `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs:417-428`

Note: The error messages for time validation are inconsistent:
- 12-hour format: "Time hour must be between 1 and 12."
- 24-hour format: "Time hour must be between 0 and 23."
- Minutes/seconds: "Time minute must be between 0 and 59." / "Time second must be between 0 and 59."

This is correct behavior (12-hour vs 24-hour formats), but the error messages could be more consistent in format.

### Low: Missing documentation for public methods

Location: Multiple widget files

Note: Many public methods lack documentation comments. For example, `from_config`, `from_prompt`, `widget()`, `content()`, `set_text()`, `emit_*` methods, etc. should all have godoc-style comments explaining their purpose and usage.

### Low: Unused imports

Location: Various files

Note: The build shows 340 warnings, mostly unused imports. While not blocking, these should be cleaned up for code quality.

## Secret Scan Results

No secrets or sensitive data found in the branch changes.

## Dependency Review

### Newly Added Dependencies

None.

### Updated Existing Dependencies

None.

### Existing Dependencies with Newer Versions Available

Informational only - no critical security impact.

### Vulnerability Findings

- `instant` 0.1.13 (unmaintained) - RUSTSEC-2024-0384
- `paste` 1.0.15 (unmaintained) - RUSTSEC-2024-0436

Both are transitive dependencies, not newly added by this branch. No critical or high severity vulnerabilities found.

## Files Reviewed

- `src/ui/blueprint/prompt_dialog/mod.rs` — Module exports and trait definitions
- `src/ui/blueprint/prompt_dialog/prompt_dialog_shell/mod.rs` — Main dialog shell implementation
- `src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs` — String input widget
- `src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs` — Number input widget
- `src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs` — Date input widget
- `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs` — Time input widget
- `src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs` — Date-time input widget
- `src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs` — Predefined values widget
- `src/ui/prompt_runner/mod.rs` — Integration with runtime prompt flow

## Behavior Checked

- Prompt dialog shell creates successfully with proper GTK window setup
- Run Report button tracks single widget validity
- Run Report button requires all widgets to be valid before enabling
- All prompt widget types report validity and content changes correctly
- All prompt widget types accept valid inputs and reject invalid inputs
- All prompt widget types emit initial state on listener connection
- Integration with runtime prompt flow works correctly
- Shell can be dropped after callback registration without panicking (ticket 9c regression test passes)

## Notes and Limitations

- No secrets or sensitive data were committed
- No authentication or authorization code was modified (this is a UI dialog, not auth)
- No network calls or external dependencies were added
- No cryptography was implemented or modified
- No user input validation was weakened
