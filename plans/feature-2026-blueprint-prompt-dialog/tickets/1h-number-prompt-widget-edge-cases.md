# Ticket 1h: Cover number prompt validation edge cases

## Goal

Expand the number prompt widget coverage so min/max bounds are tested at their
edges, not only through the generic parse-invalid path.

## Scope

- Add unit tests for the number prompt widget's min and max boundary cases.
- Verify the widget rejects values below the configured minimum.
- Verify the widget rejects values above the configured maximum.
- Verify the widget accepts values exactly on the configured boundaries.
- Keep the widget-owned parsing and range validation behavior unchanged.

## Verification

- `cargo test number_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] Number prompt widget rejects values below the configured minimum.
- [x] Number prompt widget rejects values above the configured maximum.
- [x] Number prompt widget accepts values exactly on the configured boundaries.
