# Ticket 1c: Build the date prompt input widget

## Goal

Create a Blueprint-backed runtime input widget for date prompts.

## Scope

- Add a reusable date prompt input widget under `src/ui/blueprint/prompt_dialog/`.
- Use the plan-folder Blueprint layout as the design reference for the runtime date input.
- Include a calendar popover/button that writes the selected date back into the entry.
- Preserve the current runtime rules:
  - typed dates must match the widget's format
  - invalid dates are rejected by the widget
  - the widget owns the date-format validation rules
- Emit the current value and validity immediately after initialization and again whenever the text changes or the calendar selection changes.

## Verification

- `cargo test date_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] Date prompt widget exists as a reusable Blueprint-backed runtime input widget.
- [x] Date prompt widget includes a calendar popover for date selection.
- [x] Date prompt widget owns format and date validation.
- [x] Date prompt widget reports value and validity changes to the prompt shell.
