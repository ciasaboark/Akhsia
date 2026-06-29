# Ticket: Fix prompt widget trait recursion

Depends on: None

## Summary

The runtime prompt widgets expose a `PromptWidgetValidity` trait implementation so the prompt shell can query each widget’s current value and validity. Right now, the trait implementations for the six widget types call the same-named inherent methods recursively, which will overflow the stack if any code reaches the trait path at runtime.

Fix the naming collision by renaming each widget’s inherent validity helper to a distinct method name, then update the trait implementation to call that helper. The widgets must keep their existing validation behavior, error messages, and emitted validity state. Only the method wiring should change.

## Current Behavior

Each runtime prompt widget type defines an inherent method named `is_valid()` and also implements `PromptWidgetValidity::is_valid()`. Inside the trait impl, the code currently calls `self.is_valid()`, which resolves back to the trait method and recurses forever.

This affects all six runtime widgets:

- `src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs`
- `src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs`
- `src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs`
- `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs`
- `src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs`
- `src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs`

The review found that the unit tests pass because they do not execute the trait object path that recurses.

## Desired Behavior

After this ticket, each widget must have:

- one inherent helper method named `check_validity() -> bool`
- one `PromptWidgetValidity::is_valid()` implementation that calls `check_validity()`
- unchanged validation rules, unchanged inline error text, and unchanged validity notifications

The prompt shell and `PromptWidgetWrapper` must continue to work exactly as before, except they now call a non-recursive trait implementation.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs`
  1. Rename the inherent `is_valid(&self) -> bool` method to `check_validity(&self) -> bool`.
  2. Update `emit_validity_changed()` and any other internal callers to use `check_validity()`.
  3. Update the `PromptWidgetValidity` trait impl to call `self.check_validity()`.

- `src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs`
  1. Rename the inherent `is_valid(&self) -> bool` method to `check_validity(&self) -> bool`.
  2. Update `emit_validity_changed()` and any other internal callers to use `check_validity()`.
  3. Update the `PromptWidgetValidity` trait impl to call `self.check_validity()`.

- `src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs`
  1. Rename the inherent `is_valid(&self) -> bool` method to `check_validity(&self) -> bool`.
  2. Update `emit_validity_changed()` and any other internal callers to use `check_validity()`.
  3. Update the `PromptWidgetValidity` trait impl to call `self.check_validity()`.

- `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs`
  1. Rename the inherent `is_valid(&self) -> bool` method to `check_validity(&self) -> bool`.
  2. Update `emit_validity_changed()` and any other internal callers to use `check_validity()`.
  3. Update the `PromptWidgetValidity` trait impl to call `self.check_validity()`.

- `src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs`
  1. Rename the inherent `is_valid(&self) -> bool` method to `check_validity(&self) -> bool`.
  2. Update `emit_validity_changed()` and any other internal callers to use `check_validity()`.
  3. Update the `PromptWidgetValidity` trait impl to call `self.check_validity()`.

- `src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs`
  1. Rename the inherent `is_valid(&self) -> bool` method to `check_validity(&self) -> bool`.
  2. Update `emit_validity_changed()` and any other internal callers to use `check_validity()`.
  3. Update the `PromptWidgetValidity` trait impl to call `self.check_validity()`.

### Types, Classes, and Functions

#### Update

- `PromptWidgetValidity` in `src/ui/blueprint/prompt_dialog/mod.rs`
  - Kind: trait
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. No signature change is required.
    2. The six widget implementations listed above must call their renamed inherent helper methods instead of recursing.
    3. `PromptWidgetWrapper::is_valid()` must continue to call the trait method unchanged.
  - Behavior to preserve:
    - `PromptWidgetWrapper` still provides a unified `is_valid()` entry point.

- `AkhStringPromptInput`, `AkhNumberPromptInput`, `AkhDatePromptInput`, `AkhTimePromptInput`, `AkhDateTimePromptInput`, `AkhPredefinedValuesPromptInput`
  - Kind: struct + inherent methods
  - Current signature: each currently exposes an inherent `is_valid(&self) -> bool`
  - New signature: rename each inherent helper to `check_validity(&self) -> bool`
  - Required changes:
    1. Update the validation helper name.
    2. Update any internal caller that previously used the inherent method name.
    3. Keep the validation rules and emitted messages unchanged.
  - Behavior to preserve:
    - existing validation semantics for each widget type
    - existing content-change and validity-change emissions

### Tests

#### Update

- Test file: `src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs`
  - Existing test name: all existing string prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls to the renamed inherent helper from `is_valid()` to `check_validity()`.
    2. Keep the same assertions about valid/invalid states and error text.
    3. Do not weaken the coverage.
  - Expect:
    - the tests still pass and still validate the same widget behavior.

- Test file: `src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs`
  - Existing test name: all existing number prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls to the renamed inherent helper from `is_valid()` to `check_validity()`.
    2. Keep the same assertions about valid/invalid states and error text.
    3. Do not weaken the coverage.
  - Expect:
    - the tests still pass and still validate the same widget behavior.

- Test file: `src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs`
  - Existing test name: all existing date prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls to the renamed inherent helper from `is_valid()` to `check_validity()`.
    2. Keep the same assertions about valid/invalid states and error text.
    3. Do not weaken the coverage.
  - Expect:
    - the tests still pass and still validate the same widget behavior.

- Test file: `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs`
  - Existing test name: all existing time prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls to the renamed inherent helper from `is_valid()` to `check_validity()`.
    2. Keep the same assertions about valid/invalid states and error text.
    3. Do not weaken the coverage.
  - Expect:
    - the tests still pass and still validate the same widget behavior.

- Test file: `src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs`
  - Existing test name: all existing date-time prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls to the renamed inherent helper from `is_valid()` to `check_validity()`.
    2. Keep the same assertions about valid/invalid states and error text.
    3. Do not weaken the coverage.
  - Expect:
    - the tests still pass and still validate the same widget behavior.

- Test file: `src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs`
  - Existing test name: all existing predefined-values prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls to the renamed inherent helper from `is_valid()` to `check_validity()`.
    2. Keep the same assertions about valid/invalid states and error text.
    3. Do not weaken the coverage.
  - Expect:
    - the tests still pass and still validate the same widget behavior.

## Implementation Instructions

1. Update the six runtime prompt widget modules listed above one at a time.
2. Rename the inherent `is_valid()` helper in each module to `check_validity()`.
3. Update the module’s `emit_validity_changed()` implementation to call `check_validity()`.
4. Update the module’s `PromptWidgetValidity` trait impl to call `check_validity()` instead of recursing.
5. Update any module-local tests that call the inherent helper directly.
6. Do not change validation rules, emitted error strings, widget layout, or content-change signaling.
7. After the code changes, run the verification commands below.

## Acceptance Criteria

- [x] No runtime prompt widget trait implementation calls itself recursively.
- [x] Each runtime prompt widget still reports the same valid and invalid states as before.
- [x] Existing prompt widget tests continue to pass after the method rename.

## Out of Scope

- Do not change prompt dialog layout or styling.
- Do not change validation rules or error strings.
- Do not change the prompt shell’s resize behavior.
- Do not change `PromptWidgetWrapper` behavior.
- Do not change the app’s report execution flow.

# Verification

Run these checks after implementing this ticket:

1. Run the focused prompt-dialog tests:
   `cargo test prompt_dialog`
   - Expect the command to exit successfully.

2. Run the full build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
