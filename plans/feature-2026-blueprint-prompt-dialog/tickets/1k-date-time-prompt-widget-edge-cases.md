# Ticket 1k: Cover date-time prompt validation edge cases

## Goal

Expand the date-time prompt widget coverage so malformed combined values are
tested explicitly.

## Scope

- Add unit tests for malformed date-time separators.
- Add unit tests for invalid date components in a combined value.
- Add unit tests for invalid time components in a combined value.
- Verify the widget continues to own combined date-time parsing and validation.
- Keep the combined calendar/time picker behavior unchanged.

## Verification

- `cargo test date_time_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] Date-time prompt widget rejects malformed separators.
- [x] Date-time prompt widget rejects invalid date components.
- [x] Date-time prompt widget rejects invalid time components.
- [x] Date-time prompt widget continues to accept valid combined values.
