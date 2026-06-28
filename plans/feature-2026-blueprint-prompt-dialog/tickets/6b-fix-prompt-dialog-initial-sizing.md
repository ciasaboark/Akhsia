# Ticket 6b: Fix prompt dialog initial sizing

## Goal

Give the prompt dialog a sane starting width and make sure the first layout pass measures the loaded prompt widgets correctly.

## Scope

- Set a better default width for the prompt dialog shell so the first widget is not clipped.
- Ensure the shell re-measures after all prompt widgets have been inserted.
- Keep the scrollable height cap behavior from the resize milestone.
- Make sure the prompt dialog can render a widget title, help text, and error text without collapsing the input field.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [ ] The prompt dialog opens at a usable width.
- [ ] The prompt dialog measures its inserted widgets after construction.
- [ ] The prompt dialog leaves room for the widget title/help/error chrome without clipping the input control.
