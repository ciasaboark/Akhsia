# Ticket 6c: Collect and submit prompt values on Run Report

## Goal

Make the `Run Report` action gather the current prompt values and actually submit them back to the report execution flow.

## Scope

- Collect the current value from each loaded runtime prompt widget when `Run Report` is clicked.
- Validate every widget one last time before submission.
- Return the collected values to the caller instead of emitting an empty payload.
- Keep the shell responsible for closing the prompt window after successful submission.
- Keep the runtime prompt shell as the point where prompt values are gathered.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [ ] `Run Report` gathers the current prompt values.
- [ ] `Run Report` refuses to submit if any widget is invalid.
- [ ] The caller receives the collected runtime prompt values instead of an empty map.
