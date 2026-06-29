# Ticket 5a: Add prompt widget content-change notifications

## Goal

Have each runtime prompt widget announce when its internal content changes so the prompt shell can react to size-affecting updates.

## Scope

- Add a content-change notification signal or callback path to each runtime prompt widget.
- Emit the notification when the widget is first initialized with its parsed state.
- Emit the notification whenever the widget shows or hides an inline validation error.
- Emit the notification whenever a user interaction changes the widget's internal layout or content.
- Keep the notification independent from the validity signal.

## Verification

- `cargo test prompt_dialog --quiet`
- `cargo build --quiet`

## Checklist

- [ ] Each prompt widget emits a content-change notification on initialization.
- [ ] Each prompt widget emits a content-change notification when an inline error appears or disappears.
- [ ] The content-change notification is separate from the widget validity signal.
