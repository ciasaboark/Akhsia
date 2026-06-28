# Ticket 4b: Reject non-finite number prompt input

## Goal

Make the number prompt widget reject non-finite floating-point values such as `NaN` and infinity.

## Scope

- Treat non-finite parsed numbers as invalid input.
- Keep the existing min/max range validation behavior unchanged for finite values.
- Show the widget's inline validation error when the value is not a finite number.
- Add tests that cover `NaN`, positive infinity, and negative infinity.

## Verification

- `cargo test number_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [ ] `NaN` is rejected by the number prompt widget.
- [ ] Positive infinity is rejected by the number prompt widget.
- [ ] Negative infinity is rejected by the number prompt widget.
- [ ] Finite numeric values continue to follow the configured min/max bounds.
