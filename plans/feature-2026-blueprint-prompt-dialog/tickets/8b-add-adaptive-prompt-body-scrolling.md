# Ticket 8b: Add adaptive scrolling to the prompt body

## Goal

Make the prompt dialog choose between a natural-height layout for small prompt sets and a scrolling layout for larger prompt sets.

## Scope

- Use a non-scrolling vertical layout when the dialog has only a small number of prompts.
- Switch to a `Gtk.ScrolledWindow` layout once the prompt count exceeds the chosen threshold.
- Keep the prompt window height calculated from its widgets in the small-prompt case.
- Cap the prompt window height and allow scrolling in the large-prompt case.
- Keep the prompt widget title/help/error chrome visible in both modes.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [x] Small prompt sets use a natural-height layout.
- [x] Large prompt sets switch to a scrolling layout.
- [x] The prompt window no longer starts clipped when a prompt input is shown.
