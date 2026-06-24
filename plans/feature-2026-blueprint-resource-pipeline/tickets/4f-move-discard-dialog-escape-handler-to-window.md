# Ticket: Move discard-dialog Escape handling to the dialog window

Depends on: `tickets/4a-create-akh-discard-dialog.md`

## Summary

Move Escape-key dismissal for `AkhDiscardDialog` off the Blueprint content widget and onto the dialog window wrapper. The current discard dialog works, but the Escape controller lives on the content widget and that makes the modal keyboard path less reliable and harder to reason about.

This ticket only changes the reusable discard dialog widget. It does not rewire any application call sites.

## Current Behavior

`AkhDiscardDialogContent::new()` installs an Escape key controller directly on the content box. The dialog wrapper itself does not own or expose the Escape controller, which means the keyboard-dismissal behavior is attached lower in the widget tree than the wrapper that owns the window.

## Desired Behavior

Make the discard-dialog wrapper own the Escape controller and attach it to the dialog window itself.

Required behavior:

- The Escape controller must be installed by `AkhDiscardDialog`, not by `AkhDiscardDialogContent`.
- Pressing Escape must still trigger the same cancel path as clicking `Cancel`.
- The content widget should remain focused on layout and button wiring only.
- The dialog window wrapper should expose a test-visible hook for the installed Escape controller if needed for verification.
- Unit tests must exercise the wrapper's Escape behavior through the hook or a small internal helper, not by synthesizing a keyboard event.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/discard_dialog/mod.rs`
  1. Remove the Escape key controller from `AkhDiscardDialogContent::new()`.
  2. Add the Escape key controller to `AkhDiscardDialog` after the window and content are constructed.
  3. Keep Escape routing through the same cancel callback path used by the `Cancel` button.
  4. Add a test-visible accessor or helper on `AkhDiscardDialog` if needed so the unit tests can confirm the wrapper owns the controller.

### Types, Classes, and Functions

#### Update

- `AkhDiscardDialogContent::new` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: function
  - Required changes:
    1. Stop installing a key controller on the content widget.
    2. Keep the content widget responsible only for layout and button setup.

- `AkhDiscardDialog` in `src/ui/blueprint/discard_dialog/mod.rs`
  - Kind: struct
  - Required changes:
    1. Install the Escape controller on the window wrapper.
    2. Make the Escape path invoke the same cancel behavior as the button path.
    3. Preserve the existing modal presentation and footer callbacks.
    4. Expose a direct test hook or helper so unit tests can verify the Escape path without a synthetic keypress.

### Tests

#### Update

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Existing test module: `#[cfg(test)] mod tests`
  - New test name: `escape_controller_is_owned_by_the_dialog_wrapper`
  - Test type: unit
  - Setup:
    - construct `AkhDiscardDialog` with a sample message
  - Action:
    - assert the wrapper exposes the installed Escape controller or equivalent test-visible hook
  - Expect:
    - the Escape controller is owned by the dialog wrapper rather than the content widget
    - the dialog still exposes its normal cancel/discard/save controls

- Test file: `src/ui/blueprint/discard_dialog/mod.rs`
  - Existing test module: `#[cfg(test)] mod tests`
  - New test name: `escape_closes_via_the_cancel_path`
  - Test type: unit
  - Setup:
    - construct `AkhDiscardDialog` with a cancel callback that flips a boolean or cell
  - Action:
    - exercise the Escape dismissal path through the wrapper's test hook or direct helper instead of synthesizing a keyboard event
  - Expect:
    - the cancel callback runs
    - the dialog closes through the same path as the `Cancel` button

## Implementation Instructions

1. Remove Escape handling from the content widget constructor.
2. Add Escape handling to the dialog wrapper window.
3. Keep Escape routed through the same cancel path as the `Cancel` button.
4. Add unit tests that prove the wrapper owns the Escape controller and still closes via cancel behavior through a direct helper or test-visible hook.
5. Commit the changes after the ticket verifies successfully.

## Acceptance Criteria

- [ ] `AkhDiscardDialog` owns the Escape controller.
- [ ] The Escape key still closes the dialog via the cancel path.
- [ ] `AkhDiscardDialogContent` no longer owns Escape handling.
- [ ] Unit tests verify the Escape path through a direct helper or wrapper test hook rather than a synthetic keypress.
- [ ] The cancel/discard/save footer behavior remains unchanged.

## Out of Scope

- Do not change the dirty-report text in this ticket.
- Do not change the dirty-report wiring in `src/app.rs` in this ticket.
- Do not modify any other dialog modules in this ticket.

# Verification

Run these checks after implementing this ticket:

1. Run the discard-dialog tests:
   `cargo test ui::blueprint::discard_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Run the shared Blueprint widget tests:
   `cargo test ui::blueprint -- --nocapture`
   - Expect the command to exit successfully.

3. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
