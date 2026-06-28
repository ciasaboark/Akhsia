# Ticket 6a: Add title, help, and error chrome to prompt widgets

## Goal

Give every runtime prompt widget a consistent layout with a title area, optional help text, and inline error feedback.

## Scope

- Update each runtime prompt widget Blueprint to reserve space for:
  - a prompt title
  - an optional help/hint line
  - the editable prompt control
  - an optional inline error line
- Use the prompt metadata from `ReportPrompt` to populate the title and help text.
- Hide the help line when the prompt has no help text.
- Hide the error line when the widget is valid.
- Keep the widget-owned validation rules unchanged.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [ ] Every prompt widget shows its title text.
- [ ] Every prompt widget can show optional help text when provided.
- [ ] Every prompt widget can show inline validation errors without changing the shell layout.
