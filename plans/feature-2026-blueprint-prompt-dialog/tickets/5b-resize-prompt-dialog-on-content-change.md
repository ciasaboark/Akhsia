# Ticket 5b: Resize the prompt dialog on content changes

## Goal

Make the prompt dialog shell resize itself to the current content and switch to scrolling once the dialog reaches a fixed maximum height.

## Scope

- Reset the prompt window to its natural size after the shell has added all prompt widgets.
- Re-run the size negotiation whenever a prompt widget reports a content change.
- Cap the prompt dialog height with a scrolling container so tall prompt sets do not grow without bound.
- Keep the prompt shell's footer and action buttons usable while the main content scrolls.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [ ] The prompt dialog resets to natural size after its widgets are loaded.
- [ ] The prompt dialog re-queues a resize when a child widget reports a content change.
- [ ] The prompt dialog switches to a scrollable layout after reaching its maximum height.
