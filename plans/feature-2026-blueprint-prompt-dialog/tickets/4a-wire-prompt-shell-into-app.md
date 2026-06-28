# Ticket 4a: Wire the prompt shell into the app

## Goal

Replace the legacy runtime prompt window with the new Blueprint-backed prompt dialog shell.

## Scope

- Update the app flow to construct and present `AkhPromptDialogShell` instead of the older prompt runner window.
- Keep the existing prompt submission behavior intact.
- Continue loading the correct widget for each prompt type through the shell.
- Keep the shell as the single place that owns the runtime prompt window layout.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [x] The runtime prompt path opens the Blueprint-backed shell.
- [x] Prompt widgets still load according to their `PromptDataType`.
- [x] Prompt submission still returns the collected values to the app.
