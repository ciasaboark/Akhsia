# 15-conditional-format-condition-model: Add conditional formatting condition evaluation

Expected result: `cargo build` should pass after this task.

## Goal

Implement pure evaluation for one cell condition against one cell value.

## Target Files

- New file: `src/state/conditional_formatting.rs`
- `src/state/mod.rs`

## Steps

- [ ] Define `CellConditionV1` if it does not already exist.
- [ ] Support equal, not equal, greater than, greater than or equal, less than, less than or equal, blank, not blank, contains, starts with, and ends with.
- [ ] Store comparison values as strings.
- [ ] Reuse the value input enum from task 14 if available.
- [ ] Use numeric comparison when both the value and comparison text can parse as numbers.
- [ ] Fall back to string comparison when numeric comparison is not possible.
- [ ] Treat null as blank.
- [ ] Keep the evaluator pure.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add tests for numeric greater-than, string contains, blank/null, and decimal less-than. These tests are expected to pass.

