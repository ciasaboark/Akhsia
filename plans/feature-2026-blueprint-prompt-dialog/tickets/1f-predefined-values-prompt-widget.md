# Ticket 1f: Build the predefined-values prompt widget

## Goal

Create a Blueprint-backed runtime input widget for predefined-value prompts.

## Scope

- Add a reusable predefined-values prompt input widget under `src/ui/blueprint/prompt_dialog/`.
- Use the plan-folder Blueprint layout as the design reference for the runtime selection widget.
- Preserve the current runtime rules:
  - the widget displays the configured values as selectable choices
  - the widget reports the selected value exactly as chosen
  - the widget owns the selection validity state
- Emit the current value and validity immediately after initialization and again whenever the selection changes.

## Verification

- `cargo test predefined_values_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] Predefined-values prompt widget exists as a reusable Blueprint-backed runtime input widget.
- [x] Predefined-values prompt widget owns selection validity.
- [x] Predefined-values prompt widget reports value and validity changes to the prompt shell.
