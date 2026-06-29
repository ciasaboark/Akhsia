# Ticket 1d: Build the time prompt input widget

## Goal

Create a Blueprint-backed runtime input widget for time prompts.

## Scope

- Add a reusable time prompt input widget under `src/ui/blueprint/prompt_dialog/`.
- Use the plan-folder Blueprint layout as the design reference for the runtime time input.
- Preserve the current runtime rules:
  - typed times must match the widget's format
  - invalid times are rejected by the widget
  - the widget owns the time-format validation rules
- Emit the current value and validity immediately after initialization and again whenever the text changes or the time picker changes the text.

## Verification

- `cargo test time_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] Time prompt widget exists as a reusable Blueprint-backed runtime input widget.
- [x] Time prompt widget owns format and time validation.
- [x] Time prompt widget reports value and validity changes to the prompt shell.
