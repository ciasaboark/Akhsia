# Ticket 10b: Disable export dialog controls while export is in flight

## Goal

Keep the export dialog responsive to the native close button while preventing the user from changing export inputs while the file is being written.

## Scope

- Disable the export dialog body while export work is running.
- Disable the titlebar action area while export work is running.
- Leave the native close button enabled so the user can still close the window chrome.
- Re-enable the controls when export finishes successfully or fails.
- Keep the spinner behavior from `10a` unchanged.

## Checklist

- [x] Add a container around the dialog body that can be toggled sensitive on and off as one unit.
- [x] Add a container around the titlebar Reveal/Export action area that can be toggled sensitive on and off as one unit.
- [x] Update the export busy-state helper to disable both containers while export work is in flight.
- [x] Re-enable both containers on export failure and keep the success close path unchanged.
- [x] Add or update tests covering the disabled/enabled state transitions.

## Verification

- `cargo test export_dialog`
- `cargo build`
