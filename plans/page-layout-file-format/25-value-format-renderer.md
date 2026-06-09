# 25 Value Format Renderer

Expected end state: `cargo build` should pass. The new tests in this file should pass.

## Files To Modify

- `src/state/value_formatting.rs`

## Exact Changes

- [x] Add function:
  - signature: `pub(crate) fn format_value(value: &ValueV1, format: &ValueFormatV1) -> String`
- [x] Behavior:
  - `ValueV1::Null` returns an empty string for every format.
  - `ValueV1::Text(text)` returns `text.clone()` for every format.
  - `ValueV1::Boolean(true)` returns `"true"`.
  - `ValueV1::Boolean(false)` returns `"false"`.
  - `ValueV1::Date(date)` returns `date.clone()` for every format. Ignore date patterns in this task.
  - `ValueV1::Number(n)` with `Plain` returns `n.to_string()`.
  - `ValueV1::Number(n)` with `Number { decimals }` uses `format!("{:.*}", decimals, n)`.
  - `ValueV1::Number(n)` with `Percent { decimals }` multiplies by `100.0`, formats with decimals, then appends `%`.
  - `ValueV1::Number(n)` with `Currency { symbol, decimals }` prepends symbol to the fixed-decimal number.
- [x] Add an inline comment explaining that date pattern support is intentionally deferred because the project has not selected a date formatting dependency here.

## Tests To Add

In `src/state/value_formatting.rs` tests, add:

- test name: `format_value_formats_number_percent_and_currency`

Assertions:

- [x] `Number(12.345)` with `Number { decimals: 2 }` returns `"12.35"`.
- [x] `Number(0.125)` with `Percent { decimals: 1 }` returns `"12.5%"`.
- [x] `Number(42.0)` with `Currency { symbol: "$", decimals: 2 }` returns `"$42.00"`.

Add test:

- test name: `format_value_returns_plain_text_boolean_date_and_empty_null`

Assertions:

- [x] Text `"abc"` returns `"abc"`.
- [x] Boolean true returns `"true"`.
- [x] Boolean false returns `"false"`.
- [x] Date `"2026-05-30"` returns `"2026-05-30"`.
- [x] Null returns `""`.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.

## Notes

- `cargo build` passed with warnings.
- `cargo test` passed with warnings.
