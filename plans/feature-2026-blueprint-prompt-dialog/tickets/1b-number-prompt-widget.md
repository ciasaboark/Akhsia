# Ticket 1b: Build the number prompt input widget

## Goal

Create a Blueprint-backed runtime input widget for numeric prompts.

## Scope

- Add a reusable number prompt input widget under `src/ui/blueprint/prompt_dialog/`.
- Use the plan-folder Blueprint layout as the design reference for the runtime numeric input.
- Preserve the current runtime rules:
  - numeric input is collected from one entry
  - the widget validates parseability as a number
  - optional minimum and maximum bounds are owned by the widget
- Emit the current value and validity immediately after initialization and again whenever the text changes.

## Verification

- `cargo test number_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] Number prompt widget exists as a reusable Blueprint-backed runtime input widget.
- [x] Number prompt widget owns parse and min/max validation.
- [x] Number prompt widget reports value and validity changes to the prompt shell.
