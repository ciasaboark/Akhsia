# Ticket 2a: Build the prompt dialog shell

## Goal

Create the reusable prompt dialog window shell with a `Gtk.Window` root and a placeholder area for prompt inputs.

## Scope

- Add the new prompt dialog shell under `src/ui/blueprint/prompt_dialog/`.
- Use the plan-folder `Gtk.Window` Blueprint as the shell design reference.
- Include:
  - the dialog window root
  - a titlebar with the native close button
  - a `Run Report` action in the titlebar area
  - a vertical content box placeholder for the dynamic prompt widgets
- Keep the shell generic so later tickets can populate it with per-prompt widgets.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [ ] Prompt dialog shell exists as a reusable Blueprint-backed window.
- [ ] Shell exposes a placeholder box for dynamic prompt widgets.
- [ ] Shell includes a `Run Report` action in the titlebar.
