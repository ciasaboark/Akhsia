# Ticket 3b: Gate Run Report on widget validity

## Goal

Disable the `Run Report` action until every loaded prompt widget reports a valid value.

## Scope

- Keep the prompt shell listening for validity changes from every active prompt widget.
- Aggregate those validity states in the shell.
- Disable `Run Report` whenever any prompt widget is invalid.
- Re-enable `Run Report` only when all widgets are valid.
- Keep each widget responsible for its own validation rules and inline feedback.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [x] The prompt shell tracks validity from every prompt widget.
- [x] The `Run Report` action is disabled until all widgets are valid.
- [x] Widgets continue to own their own validation messages and rules.
