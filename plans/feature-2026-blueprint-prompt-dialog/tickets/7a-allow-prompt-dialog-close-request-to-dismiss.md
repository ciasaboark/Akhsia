# Ticket 7a: Allow prompt dialog close requests to dismiss the window

## Goal

Make the runtime prompt dialog close normally when the user clicks the native close button or otherwise dismisses the window.

## Scope

- Allow the prompt dialog's `close_request` handler to fall through so GTK can close the window.
- Keep the shell's cancel callback available for future cleanup hooks.
- Leave the `Run Report` submission path unchanged.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [x] The prompt dialog closes when the native window close control is used.
- [x] The prompt dialog no longer swallows the close request.
- [x] `Run Report` behavior remains unchanged.
