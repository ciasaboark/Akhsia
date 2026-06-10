# 14-value-format-model-and-helper: Add value formatting model and helper

Expected result: `cargo build` should pass after this task.

## Goal

Implement simple deterministic value-to-string formatting for saved table column formats.

## Target Files

- New file: `src/state/value_formatting.rs`
- `src/state/mod.rs`

## Steps

- [ ] Define a small input enum for values if no existing query value type fits.
- [ ] Define `ValueFormatV1` variants for Text, Number, Boolean, Date, Time, and DateTime.
- [ ] Implement `format_value_v1(value, format) -> String` or equivalent.
- [ ] Text returns string values and uses `null_text` for null.
- [ ] Number supports optional decimal places, prefix, suffix, negative minus sign, negative parentheses, and null text.
- [ ] Add thousands separator only if it stays simple and deterministic.
- [ ] Boolean supports true, false, and null labels.
- [ ] Date/Time/DateTime may pass through string values and should still use null text.
- [ ] Do not add locale-aware formatting.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add tests for number with 2 decimals and prefix, negative parentheses, null text, and boolean custom labels. These tests are expected to pass.

