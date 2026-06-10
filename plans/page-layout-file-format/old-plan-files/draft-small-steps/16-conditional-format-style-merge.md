# 16-conditional-format-style-merge: Apply conditional formatting rules in array order

Expected result: `cargo build` should pass after this task.

## Goal

Apply matching conditional formatting rules to a base cell style.

## Target Files

- `src/state/conditional_formatting.rs`
- `src/state/report_layout.rs` only if style structs belong there

## Steps

- [ ] Define `CellStyleV1` with optional style fields such as text color, background color, bold, italic, alignment, or other simple fields.
- [ ] Define `ConditionalFormatRuleV1` with enabled flag, condition, and style override.
- [ ] Add a pure helper that starts with a base `CellStyleV1` and applies matching enabled rules in array order.
- [ ] Later matching rules override earlier matching rules for the same property.
- [ ] Treat `None` style fields as not specified.
- [ ] Ignore disabled rules.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add tests for later rule overriding background color, disabled matching rule not applying, and text style merge preserving unspecified properties. These tests are expected to pass.

