# 27 Conditional Format Style Merge

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/conditional_formatting.rs`

## Exact Changes

- [x] Add struct `CellStyleV1`.
- [x] Derive `Clone, Debug, Default, PartialEq, Eq`.
- [x] Fields:
  - `pub(crate) text_color: Option<String>`
  - `pub(crate) background_color: Option<String>`
  - `pub(crate) bold: Option<bool>`
- [x] Add struct `ConditionalFormatRuleV1`.
- [x] Derive `Clone, Debug, PartialEq`.
- [x] Fields:
  - `pub(crate) condition: CellConditionV1`
  - `pub(crate) style: CellStyleV1`
- [x] Add function:
  - signature: `pub(crate) fn merge_cell_style(base: &CellStyleV1, overlay: &CellStyleV1) -> CellStyleV1`
- [x] Merge behavior:
  - for each field, use overlay value when `Some`, otherwise keep base value.
- [x] Add function:
  - signature: `pub(crate) fn apply_conditional_format_rules(value: &ValueV1, base: &CellStyleV1, rules: &[ConditionalFormatRuleV1]) -> CellStyleV1`
- [x] Rule behavior:
  - start with `base.clone()`.
  - for each rule in order, if `condition_matches` is true, merge that rule style over the current style.
  - later matching rules override earlier matching rules for fields they set.
- [x] Add header comments for both structs and both functions.

## Tests To Add

In `src/state/conditional_formatting.rs` tests, add:

- test name: `merge_cell_style_uses_overlay_values_when_present`

Assertions:

- [x] Base has text color `"black"`, background `None`, bold `Some(false)`.
- [x] Overlay has text color `None`, background `"yellow"`, bold `Some(true)`.
- [x] Merged text color is `"black"`.
- [x] Merged background is `"yellow"`.
- [x] Merged bold is `Some(true)`.

Add test:

- test name: `apply_conditional_format_rules_merges_matching_rules_in_order`

Assertions:

- [x] Base text color is `"black"`.
- [x] First matching rule sets background `"yellow"`.
- [x] Second matching rule sets text color `"red"`.
- [x] Include one nonmatching rule that sets bold true.
- [x] Result text color is `"red"`.
- [x] Result background is `"yellow"`.
- [x] Result bold remains `None`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
