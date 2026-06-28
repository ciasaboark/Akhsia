# Ticket 1i: Cover date prompt validation edge cases

## Goal

Expand the date prompt widget coverage so invalid formats and impossible dates
are tested explicitly.

## Scope

- Add unit tests for invalid date format strings.
- Add unit tests for impossible calendar dates such as February 30th.
- Verify the widget continues to own date parsing and validation.
- Keep the calendar selection behavior unchanged.

## Verification

- `cargo test date_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] Date prompt widget rejects invalid format strings.
- [x] Date prompt widget rejects impossible date values.
- [x] Date prompt widget continues to accept valid dates at the configured format.
