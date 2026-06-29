# Ticket 8a: Use a real window titlebar for the prompt dialog

## Goal

Make the prompt dialog use the Blueprint header bar as the actual window titlebar so GTK does not render a second set of OS window controls above it.

## Scope

- Move the prompt dialog `HeaderBar` from the body content into the window's `titlebar` slot.
- Keep the header bar title centered.
- Keep only the desired native window controls visible.
- Preserve the existing `Run Report` action placement in the header bar.
- Keep the prompt body content unchanged aside from removing the inline header-bar duplicate.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [x] The prompt dialog shows a single titlebar area.
- [x] The native OS window controls no longer appear above the Blueprint titlebar.
- [x] `Run Report` remains available in the titlebar.
