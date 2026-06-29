# Ticket 1j: Cover time prompt validation edge cases

## Goal

Expand the time prompt widget coverage so invalid formats and out-of-range
times are tested explicitly.

## Scope

- Add unit tests for invalid time format strings.
- Add unit tests for out-of-range time values.
- Verify the widget continues to own time parsing and validation.
- Keep the picker selection behavior unchanged.

## Verification

- `cargo test time_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] Time prompt widget rejects invalid format strings.
- [x] Time prompt widget rejects out-of-range time values.
- [x] Time prompt widget continues to accept valid times at the configured format.
