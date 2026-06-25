# Normalize reusable dialog button closing

## Security finding

Not a security finding. This is a correctness and UX regression in the reusable dialog wrappers.

## Impact

Buttons in the reusable discard dialog can remain open if a caller forgets to attach a callback. That makes destructive confirmation dialogs appear broken and can leave users stranded in modal windows.

## Required changes

- [ ] Make `AkhDiscardDialog` close its window from the button handlers even when no callback is registered.
- [ ] Keep the callback execution order as "callback first, close second" for cancel, discard, and save buttons.
- [ ] Add regression tests for the no-callback close path and the existing callback path.

## Files likely involved

- `src/ui/blueprint/discard_dialog/mod.rs`
- `src/ui/blueprint/error_dialog/mod.rs`
- `src/ui/blueprint/alert_dialog/mod.rs`

## Verification

- [ ] Run `cargo test`
- [ ] Confirm the discard dialog buttons close the window even without registered callbacks
- [ ] Confirm existing callback-based button behavior still closes the window after the callback runs

## Review notes

The current branch already closes alert-dialog and error-dialog action paths after callbacks. The missing behavior is the discard dialog's ability to close even when a caller forgets to register a callback.
