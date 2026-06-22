# Ticket: Create the reusable AkhConnectionActionBar helper

Depends on: `tickets/10b-akh-manage-connection-dialog-actions.md`

## Summary

Create the shared Blueprint-backed action bar used by the manage-connections sidebar and, where appropriate, the top-level manage shell. This helper should own the import/add button row so the button layout and callback wiring live in one place instead of being duplicated across the sidebar and manage-window code.

## Current Behavior

`src/ui/manage_connections.rs` currently builds the import/add button row directly inside `show_manage_connections_window`. The buttons are not yet reusable as a shared Blueprint component.

## Desired Behavior

Add a reusable `AkhConnectionActionBar` helper that:

- renders the shared import/add button row in Blueprint
- preserves the current button labels and icon usage
- exposes click callbacks for import and add
- can be embedded in the sidebar and reused by the manage shell if needed

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the manage-connections Blueprint module tree if it is not already exported by earlier tickets.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the action-bar submodule.

- `src/ui/blueprint/manage_connections/action_bar/mod.rs`
  1. Create the `AkhConnectionActionBar` Blueprint widget wrapper.
  2. Preserve the existing import/add button labels and icon usage.
  3. Add unit tests for the button labels and callbacks.

- `src/ui/blueprint/manage_connections/action_bar/action_bar.blp`
  1. Define the shared action-bar layout in Blueprint DSL.
  2. Include the import and add buttons.
  3. Bind the template children needed by the Rust wrapper.

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  1. Replace the inline import/add row with `AkhConnectionActionBar`.
  2. Preserve the sidebar layout and action behavior.

- `src/ui/manage_connections.rs`
  1. Update the manage-window construction to use the shared action bar where needed.
  2. Keep the existing import/add behavior unchanged.

### Types, Classes, and Functions

#### Create

- `AkhConnectionActionBar` in `src/ui/blueprint/manage_connections/action_bar/mod.rs`
  - Kind: GTK subclass / helper widget
  - Signature: `pub(crate) struct AkhConnectionActionBar`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs: optional callbacks for import and add actions
  - Output/return value: a reusable import/add button row
  - Behavior:
    - shows the current import/add button labels and icons
    - forwards button clicks to the provided callbacks
  - Errors/exceptions: Must not throw

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/action_bar/mod.rs`
  - Test name: `constructs_action_bar_with_import_and_add_buttons`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - construct the action bar with dummy callbacks
  - Action:
    - instantiate `AkhConnectionActionBar`
  - Expect:
    - the import and add buttons are present
    - the callbacks fire when the buttons are clicked
  - Mocks/fixtures:
    - dummy callback counters or boolean flags
  - Existing behavior to preserve:
    - the widget can be instantiated without a sidebar parent

## Implementation Instructions

1. Create the shared action-bar helper under the new Blueprint manage-connections module tree.
2. Move the import/add button row out of the sidebar and manage-shell code paths.
3. Preserve the existing button labels, icons, and click behavior.

## Acceptance Criteria

- [ ] `AkhConnectionActionBar` exists as a Blueprint-backed helper widget.
- [ ] The helper shows the import and add buttons.
- [ ] The buttons invoke the provided callbacks.
- [ ] The helper can be instantiated in a GTK unit test.

## Out of Scope

- Do not change the connection editor widgets.
- Do not change the connection display widgets.
- Do not change the schema editor widget.
- Do not change the dialog shells except for the shared button-row extraction.

# Verification

Run these checks after implementing this ticket:

1. Run the focused action-bar tests:
   `cargo test manage_connections::action_bar -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
