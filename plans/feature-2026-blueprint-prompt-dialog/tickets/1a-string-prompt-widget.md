# Ticket 1a: Build the string prompt input widget

## Goal

Create a Blueprint-backed runtime input widget for string prompts.

## Scope

- Add a reusable string prompt input widget under `src/ui/blueprint/prompt_dialog/`.
- Use the plan-folder Blueprint layout as the design reference for the runtime `Entry`.
- Preserve the current runtime rules:
  - the value comes from a single text entry
  - minimum and maximum length limits are owned by the widget
  - the widget reports its own validity state
- Emit the current value and validity immediately after initialization and again whenever the text changes.

## Verification

- `cargo test string_prompt --quiet`
- `cargo build --quiet`

## Checklist

- [x] String prompt widget exists as a reusable Blueprint-backed runtime input widget.
- [x] String prompt widget owns min/max length validation.
- [x] String prompt widget reports value and validity changes to the prompt shell.
