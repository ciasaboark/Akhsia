# 26 Conditional Format Condition Model

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/mod.rs`
- `src/state/conditional_formatting.rs`

## Exact Changes

### `src/state/mod.rs`

- [x] Add `pub(crate) mod conditional_formatting;`.

### `src/state/conditional_formatting.rs`

- [x] Create this new file.
- [x] Import `ValueV1` from `super::value_formatting`.
- [x] Add enum `CellConditionV1`.
- [x] Derive `Clone, Debug, PartialEq`.
- [x] Variants:
  - `IsBlank`
  - `IsNotBlank`
  - `TextContains(String)`
  - `NumberGreaterThan(f64)`
  - `NumberLessThan(f64)`
  - `NumberEqualTo(f64)`
- [x] Add function:
  - signature: `pub(crate) fn condition_matches(condition: &CellConditionV1, value: &ValueV1) -> bool`
- [x] Behavior:
  - `IsBlank` returns true for `Null` and `Text("")`.
  - `IsNotBlank` returns the inverse of `IsBlank`.
  - `TextContains(needle)` returns true only for `ValueV1::Text(text)` where `text.contains(needle)`.
  - Number variants return true only for `ValueV1::Number`.
  - Numeric equality should use exact equality for this task.
- [x] Add header comments for the enum and function.

## Tests To Add

In `src/state/conditional_formatting.rs`, add `#[cfg(test)] mod tests`.

Add test:

- test name: `condition_matches_blank_and_not_blank_values`

Assertions:

- [x] `IsBlank` matches `Null`.
- [x] `IsBlank` matches `Text("")`.
- [x] `IsBlank` does not match `Text("x")`.
- [x] `IsNotBlank` matches `Text("x")`.
- [x] `IsNotBlank` does not match `Null`.

Add test:

- test name: `condition_matches_text_contains_and_numeric_comparisons`

Assertions:

- [x] `TextContains("ell")` matches `Text("hello")`.
- [x] `TextContains("ell")` does not match `Text("world")`.
- [x] `NumberGreaterThan(5.0)` matches `Number(6.0)`.
- [x] `NumberLessThan(5.0)` matches `Number(4.0)`.
- [x] `NumberEqualTo(5.0)` matches `Number(5.0)`.
- [x] `NumberGreaterThan(5.0)` does not match `Text("6")`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings after fixing the blank-condition pattern guard.
- `cargo test` passed with warnings after fixing the blank-condition pattern guard.
