# Ticket: Fix prompt widget trait method collisions

Depends on: None

## Summary

The runtime prompt widget trait is now safe from the original `is_valid()` recursion bug, but the six widget types still have inherent methods named `value()`, `connect_validity_changed()`, and `connect_content_changed()` that collide with the methods required by `PromptWidgetValidity`. In each widget module, the trait implementation currently forwards to `self.value()` and the connection methods using the same names, which resolves to the trait methods again and can recurse infinitely at runtime.

Rename the inherent helper methods so the trait implementation can call distinct non-recursive helpers. Keep the user-visible widget behavior unchanged: the widgets must still expose the same value text, still emit validity callbacks immediately, and still emit content-change callbacks immediately when internal content changes.

## Current Behavior

Each runtime prompt widget module defines inherent methods with the same names as the `PromptWidgetValidity` trait methods:

- `src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs`
- `src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs`
- `src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs`
- `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs`
- `src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs`
- `src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs`

In each module:

- the inherent `value(&self) -> String` method returns the current answer text
- the inherent `connect_validity_changed<F>(&self, callback: F)` method registers immediate-and-future validity callbacks
- the inherent `connect_content_changed<F>(&self, callback: F)` method registers immediate-and-future content-change callbacks
- the `PromptWidgetValidity` trait implementation uses the same method names and currently resolves back to itself

That means any code path that uses the trait interface through `PromptWidgetWrapper` or a trait object can still hit infinite recursion.

## Desired Behavior

After this ticket:

- each widget module must use non-conflicting inherent helper names for the value and callback methods
- the `PromptWidgetValidity` implementation for each widget must call those renamed inherent helpers directly
- the widget state, validation messages, and callback semantics must remain unchanged
- the `PromptWidgetWrapper` API must keep exposing `value()`, `is_valid()`, `connect_validity_changed()`, and `connect_content_changed()` exactly as before

Use these inherent helper names in every widget module:

- `raw_value(&self) -> String`
- `connect_value_changed_listener<F>(&self, callback: F)`
- `connect_validity_changed_listener<F>(&self, callback: F)`
- `connect_content_changed_listener<F>(&self, callback: F)`

Do not rename `PromptWidgetValidity` or `PromptWidgetWrapper`.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs`
  1. Rename the inherent `value()` helper to `raw_value()`.
  2. Rename the inherent `connect_validity_changed()` helper to `connect_validity_changed_listener()`.
  3. Rename the inherent `connect_content_changed()` helper to `connect_content_changed_listener()`, and update the trait impl and internal call sites to use the renamed helpers.

- `src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs`
  1. Rename the inherent `value()` helper to `raw_value()`.
  2. Rename the inherent `connect_validity_changed()` helper to `connect_validity_changed_listener()`.
  3. Rename the inherent `connect_content_changed()` helper to `connect_content_changed_listener()`, and update the trait impl and internal call sites to use the renamed helpers.

- `src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs`
  1. Rename the inherent `value()` helper to `raw_value()`.
  2. Rename the inherent `connect_validity_changed()` helper to `connect_validity_changed_listener()`.
  3. Rename the inherent `connect_content_changed()` helper to `connect_content_changed_listener()`, and update the trait impl and internal call sites to use the renamed helpers.

- `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs`
  1. Rename the inherent `value()` helper to `raw_value()`.
  2. Rename the inherent `connect_validity_changed()` helper to `connect_validity_changed_listener()`.
  3. Rename the inherent `connect_content_changed()` helper to `connect_content_changed_listener()`, and update the trait impl and internal call sites to use the renamed helpers.

- `src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs`
  1. Rename the inherent `value()` helper to `raw_value()`.
  2. Rename the inherent `connect_validity_changed()` helper to `connect_validity_changed_listener()`.
  3. Rename the inherent `connect_content_changed()` helper to `connect_content_changed_listener()`, and update the trait impl and internal call sites to use the renamed helpers.

- `src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs`
  1. Rename the inherent `value()` helper to `raw_value()`.
  2. Rename the inherent `connect_validity_changed()` helper to `connect_validity_changed_listener()`.
  3. Rename the inherent `connect_content_changed()` helper to `connect_content_changed_listener()`, and update the trait impl and internal call sites to use the renamed helpers.

### Types, Classes, and Functions

#### Update

- `PromptWidgetValidity` in `src/ui/blueprint/prompt_dialog/mod.rs`
  - Kind: trait
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. No trait signature change is required.
    2. The six widget implementations must call the renamed inherent helper methods instead of the trait methods.
    3. `PromptWidgetWrapper` must continue to route through the trait methods unchanged.
  - Behavior to preserve:
    - `PromptWidgetWrapper::value()` still returns the current widget value.
    - `PromptWidgetWrapper::connect_validity_changed()` and `PromptWidgetWrapper::connect_content_changed()` still register callbacks immediately and keep them registered for later updates.

- `AkhStringPromptInput`, `AkhNumberPromptInput`, `AkhDatePromptInput`, `AkhTimePromptInput`, `AkhDateTimePromptInput`, `AkhPredefinedValuesPromptInput`
  - Kind: struct + inherent methods
  - Current signature: each currently exposes inherent `value()`, `connect_validity_changed()`, and `connect_content_changed()` helpers
  - New signature: rename those helpers to `raw_value()`, `connect_validity_changed_listener()`, and `connect_content_changed_listener()`
  - Required changes:
    1. Update every internal caller to use the renamed helper names.
    2. Update each `PromptWidgetValidity` impl to call the renamed helpers directly.
    3. Preserve the immediate callback emission behavior in each helper.
  - Behavior to preserve:
    - widget value text, validation messages, and callback ordering

### Tests

#### Update

- Test file: `src/ui/blueprint/prompt_dialog/string_prompt_input/mod.rs`
  - Existing test name: all string prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls from `value()`/`connect_validity_changed()`/`connect_content_changed()` on the inherent widget type to the renamed helpers where the tests use inherent methods directly.
    2. Keep the same validity and callback assertions.
    3. Preserve the edge-case coverage already present in the module.
  - Expect:
    - the tests continue to prove the same string widget behavior after the rename.

- Test file: `src/ui/blueprint/prompt_dialog/number_prompt_input/mod.rs`
  - Existing test name: all number prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls from `value()`/`connect_validity_changed()`/`connect_content_changed()` on the inherent widget type to the renamed helpers where needed.
    2. Keep the same validity and callback assertions.
    3. Preserve the edge-case coverage already present in the module.
  - Expect:
    - the tests continue to prove the same number widget behavior after the rename.

- Test file: `src/ui/blueprint/prompt_dialog/date_prompt_input/mod.rs`
  - Existing test name: all date prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls from `value()`/`connect_validity_changed()`/`connect_content_changed()` on the inherent widget type to the renamed helpers where needed.
    2. Keep the same validity and callback assertions.
    3. Preserve the edge-case coverage already present in the module.
  - Expect:
    - the tests continue to prove the same date widget behavior after the rename.

- Test file: `src/ui/blueprint/prompt_dialog/time_prompt_input/mod.rs`
  - Existing test name: all time prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls from `value()`/`connect_validity_changed()`/`connect_content_changed()` on the inherent widget type to the renamed helpers where needed.
    2. Keep the same validity and callback assertions.
    3. Preserve the edge-case coverage already present in the module.
  - Expect:
    - the tests continue to prove the same time widget behavior after the rename.

- Test file: `src/ui/blueprint/prompt_dialog/date_time_prompt_input/mod.rs`
  - Existing test name: all date-time prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls from `value()`/`connect_validity_changed()`/`connect_content_changed()` on the inherent widget type to the renamed helpers where needed.
    2. Keep the same validity and callback assertions.
    3. Preserve the edge-case coverage already present in the module.
  - Expect:
    - the tests continue to prove the same date-time widget behavior after the rename.

- Test file: `src/ui/blueprint/prompt_dialog/predefined_values_prompt_input/mod.rs`
  - Existing test name: all predefined-values prompt widget tests in that module
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Update any direct calls from `value()`/`connect_validity_changed()`/`connect_content_changed()` on the inherent widget type to the renamed helpers where needed.
    2. Keep the same validity and callback assertions.
    3. Preserve the edge-case coverage already present in the module.
  - Expect:
    - the tests continue to prove the same predefined-values widget behavior after the rename.

## Implementation Instructions

1. Update the six runtime prompt widget modules listed above one at a time.
2. Rename the inherent `value()` helper in each module to `raw_value()`.
3. Rename the inherent callback-registration helpers in each module to `connect_validity_changed_listener()` and `connect_content_changed_listener()`.
4. Update the module’s `PromptWidgetValidity` trait impl to call the renamed helpers directly.
5. Update any module-local tests that call the inherent helpers directly.
6. Do not change validation rules, emitted error strings, widget layout, or content-change signaling.
7. After the code changes, run the verification commands below.

## Acceptance Criteria

- [x] No runtime prompt widget trait implementation can recurse through a same-named inherent method for `value()`, `connect_validity_changed()`, or `connect_content_changed()`.
- [x] Each runtime prompt widget still reports the same value text, valid states, and callback behavior as before.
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
