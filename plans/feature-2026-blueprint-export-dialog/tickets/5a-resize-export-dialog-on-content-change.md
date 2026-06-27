# Ticket: Resize export dialog after content changes

Depends on: `tickets/5b-merge-export-validation-message-rows.md`

## Summary

Make the export dialog recalculate its height whenever the visible shell content changes. The export shell already swaps the active config panel between CSV and XLSX and already shows or hides inline validation rows for the filename and folder fields. After each of those changes, the dialog should return to its natural size request and ask GTK to renegotiate layout so the window grows or shrinks to match the current contents.

GTK4 documentation checked for this ticket:

- `Gtk.Window.set_default_size(width, height)` accepts `-1` to unset the default size and use the natural size request instead. The docs say this can be done while the window is showing to reset it to its initial size.
- `Gtk.Widget.queue_resize()` marks a widget for size renegotiation when its size request changes.
- The Google suggestion to call `dialog.resize(1, 1)` is not the GTK4 API path verified here. Do not implement that pattern unless the repository already provides a wrapper that deliberately maps to a different GTK4 call.

## Current Behavior

The export dialog already swaps the active config panel and already toggles validation rows, but the window height does not have an explicit resize reset tied to those content changes. The dialog can keep the previous size even when the active panel or validation messages need less or more height.

## Desired Behavior

When the dialog content changes in any of these ways:

- the active export format changes from CSV to XLSX or from XLSX to CSV
- the filename validation label becomes visible or hidden
- the folder validation label becomes visible or hidden

the export dialog must:

1. reset its default size so GTK can use the natural height request of the current content
2. queue a resize so GTK recomputes the layout after the new content is in place
3. keep the dialog open and visible while the size update happens

The resize behavior must preserve these rules:

- The dialog should shrink when validation messages disappear.
- The dialog should grow when validation messages appear.
- The dialog should recompute after the new config panel has been inserted.
- The dialog should not leave permanent blank space for hidden validation rows.
- The implementation should not rely on a GTK4 `resize(1, 1)` call.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Add or update a private helper that resets the window default size to natural size and queues a resize after the shell content changes.
  2. Call that helper after the active config panel is swapped in `install_format_handlers()`.
  3. Call that helper after validation visibility changes in `refresh_export_validation_state()` or the helper it uses to show and hide the validation labels.

- `src/ui/blueprint/export_dialog/mod.rs`
  1. Update the resize-related unit tests so they verify the shell requests a new layout after a format swap.
  2. Add a regression test that toggling validation rows visible and hidden causes the resize helper to run.
  3. Keep the existing validation and suffix tests intact.

### Types, Classes, and Functions

#### Update

- `AkhExportDialog` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: class
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Add a resize helper or extend the existing helper that triggers a GTK size renegotiation.
    2. Invoke that helper after the shell swaps the config panel.
    3. Invoke that helper after validation labels change visibility.
  - Behavior to preserve:
    - The dialog must still remember the active CSV or XLSX panel and keep the suffix-sync behavior unchanged.

- `AkhExportDialogContent::queue_resize_to_content` in `src/ui/blueprint/export_dialog/mod.rs`
  - Kind: method
  - Current signature: `pub(crate) fn queue_resize_to_content(&self)`
  - New signature: unchanged, unless the implementation needs a narrower helper boundary.
  - Required changes:
    1. Ensure the helper actually resets the default size to natural size before queuing resize.
    2. Use the helper from both format-swap and validation-visibility code paths.
    3. If the helper must defer work until GTK finishes measuring the new child, schedule the reset and resize on the GTK main loop.
  - Behavior to preserve:
    - The helper must not alter the selected format, filename text, folder text, or inline validation text.

### Tests

#### Update

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Existing test name: `akh_export_dialog_requests_a_resize_after_format_swap`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that swapping from CSV to XLSX triggers the resize helper after the new panel is inserted.
    2. Verify the helper runs after the visible config panel changes, not before the switch completes.
    3. Keep the existing panel-swap and artwork assertions covered by the test suite.
  - Expect:
    - The dialog requests a new size calculation after the format changes.
  - Existing behavior to preserve:
    - The active config panel still switches correctly and the info card still updates.

#### Create

- Test file: `src/ui/blueprint/export_dialog/mod.rs`
  - Test name: `akh_export_dialog_requests_a_resize_when_validation_rows_change_visibility`
  - Test type: unit
  - Setup:
    - Construct an export dialog with a valid folder and filename.
  - Action:
    - Force a validation error to show, then clear it again.
  - Expect:
    - The dialog requests a resize after the validation label becomes visible.
    - The dialog requests another resize after the validation label becomes hidden again.
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - Validation messages still show the same error and warning text.

## Implementation Instructions

1. Use the GTK4-supported resize path for the shell: reset the window default size to natural size, then queue a resize.
2. Do not implement a `resize(1, 1)` call just because a web search suggested it.
3. Trigger the resize path after swapping the active config panel and after toggling the filename or folder validation labels.
4. Keep the suffix update, validation messages, and export submission behavior unchanged.
5. If the resize needs to happen after GTK has measured the new content, defer the helper to the GTK main loop instead of forcing a different dialog architecture.

## Acceptance Criteria

- [ ] Swapping between CSV and XLSX requests a new dialog size calculation after the new panel is in place.
- [ ] Showing a validation error requests a new dialog size calculation.
- [ ] Hiding a validation error requests a new dialog size calculation.
- [ ] The dialog uses the GTK4 natural-size reset pattern rather than a `resize(1, 1)` workaround.

## Out of Scope

- Do not change export submission behavior.
- Do not change filename suffix sync behavior.
- Do not change validation rules or validation messages.
- Do not redesign the export dialog layout.
- Do not add PDF support.

# Verification

Run these checks after implementing this ticket:

1. Run the focused export dialog tests:
   `cargo test akh_export_dialog_requests_a_resize`
   - Expect the command to exit successfully.

2. Run the broader export dialog test module:
   `cargo test export_dialog_`
   - Expect the command to exit successfully.

3. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
