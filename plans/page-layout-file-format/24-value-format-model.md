# 24 Value Format Model

Expected end state: `cargo build` should pass. The new test in this file should pass.

## Files To Modify

- `src/state/mod.rs`
- `src/state/value_formatting.rs`

## Exact Changes

### `src/state/mod.rs`

- [x] Add `pub(crate) mod value_formatting;`.

### `src/state/value_formatting.rs`

- [x] Create this new file.
- [x] Add enum `ValueV1`.
- [x] Derive `Clone, Debug, PartialEq`.
- [x] Variants:
  - `Null`
  - `Text(String)`
  - `Number(f64)`
  - `Boolean(bool)`
  - `Date(String)`
- [x] Add enum `ValueFormatV1`.
- [x] Derive `Clone, Debug, PartialEq, Eq`.
- [x] Variants:
  - `Plain`
  - `Number { decimals: usize }`
  - `Percent { decimals: usize }`
  - `Currency { symbol: String, decimals: usize }`
  - `Date { pattern: String }`
- [x] Add header comments for both enums explaining they are report-display formatting models, not database types.
- [x] Do not integrate these types into `QueryTableColumnV1` in this task.

## Test To Add

In `src/state/value_formatting.rs`, add `#[cfg(test)] mod tests`.

Add test:

- test name: `value_format_model_stores_currency_symbol_and_decimals`

Assertions:

- [x] Create `ValueFormatV1::Currency { symbol: "$".to_string(), decimals: 2 }`.
- [x] Match the enum.
- [x] Assert symbol is `"$"`.
- [x] Assert decimals is `2`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
