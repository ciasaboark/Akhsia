# Ticket 3a: Load prompt widgets dynamically

## Goal

Teach the new prompt dialog shell to create and insert the correct runtime widget for each prompt type.

## Scope

- Build the prompt widget stack or equivalent dynamic container in the shell.
- Create the correct widget for each `PromptDataType`.
- Insert the widgets into the shell's content box in prompt order.
- Keep the date widget's calendar popover and the date-time widget's combined picker behavior intact.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [ ] The prompt shell creates the correct widget for each prompt type.
- [ ] The prompt shell inserts widgets into the content box in prompt order.
- [ ] Widget-specific popup behavior remains attached to the widget that owns it.
