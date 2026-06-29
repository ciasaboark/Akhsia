# Ticket 1e: Build the date-time prompt input widget

## Goal

Create a Blueprint-backed runtime input widget for date-time prompts.

## Scope

- Add a reusable date-time prompt input widget under `src/ui/blueprint/prompt_dialog/`.
- Use the plan-folder Blueprint layout as the design reference for the combined date-time input.
- Include a date picker popover and time input behavior that write back into the entry.
- Preserve the current runtime rules:
  - typed date-time values must match the widget's format
  - invalid date-time values are rejected by the widget
  - the widget owns the date-time format validation rules
- Emit the current value and validity immediately after initialization and again whenever the text changes or the picker controls change the text.

## Verification

- `cargo test date_time_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] Date-time prompt widget exists as a reusable Blueprint-backed runtime input widget.
- [x] Date-time prompt widget includes a calendar/time picker popover.
- [x] Date-time prompt widget owns format and date-time validation.
- [x] Date-time prompt widget reports value and validity changes to the prompt shell.
