# Ticket 1l: Cover predefined-values prompt validation edge cases

## Goal

Expand the predefined-values prompt widget coverage so empty and invalid
selection states are tested explicitly.

## Scope

- Add unit tests for an empty predefined-values list.
- Add unit tests for out-of-range selections.
- Verify the widget continues to own selection validity.
- Keep the dropdown selection behavior unchanged.

## Verification

- `cargo test predefined_values_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] Predefined-values prompt widget rejects an empty configured value list.
- [x] Predefined-values prompt widget rejects out-of-range selections.
- [x] Predefined-values prompt widget continues to accept valid selections.
