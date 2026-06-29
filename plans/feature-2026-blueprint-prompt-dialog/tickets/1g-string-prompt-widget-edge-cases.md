# Ticket 1g: Cover string prompt validation edge cases

## Goal

Expand the string prompt widget coverage so the validation rules are tested at
their boundaries, not just along the happy path.

## Scope

- Add unit tests for the string prompt widget's min-length and max-length edge cases.
- Verify the widget reports invalid state when the string is too short or too long.
- Verify the widget accepts exact boundary-length values.
- Keep the widget-owned validation behavior unchanged.

## Verification

- `cargo test string_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] String prompt widget rejects values shorter than its minimum length.
- [x] String prompt widget rejects values longer than its maximum length.
- [x] String prompt widget accepts values exactly on the configured boundaries.
