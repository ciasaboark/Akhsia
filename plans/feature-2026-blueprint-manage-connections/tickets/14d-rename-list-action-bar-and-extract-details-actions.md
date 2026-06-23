# Ticket: Rename the sidebar action bar and extract the connection-details footer actions

Depends on: `tickets/14c-delete-button-text-icon-style.md`

## Summary

The manage-connections sidebar already uses a reusable action-bar widget for the import and add buttons, but the current component name is too generic. The footer action row below the selected connection details is still built inline in the manage dialog, which keeps the dialog responsible for assembling buttons instead of composing reusable Blueprint widgets.

Rename the existing sidebar action bar component to a more descriptive `connection_list_action_bar` name, add a separate reusable `connection_details_action_bar` widget for the detail-footer actions, and update the manage dialog to use that new widget instead of building the footer buttons directly.

## Current Behavior

The sidebar action bar lives under `src/ui/blueprint/manage_connections/action_bar/` and is exported as `AkhConnectionActionBar`, even though it only serves the connection list sidebar.

The selected-connection footer actions are still constructed inline in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs` inside `build_content_action_footer(...)`. That code creates the export, clone, edit, and delete buttons directly in the dialog module instead of composing a reusable Blueprint-backed widget.

## Desired Behavior

Update the manage-connections widgets so that:

- the existing sidebar action bar component is renamed to `AkhConnectionListActionBar`
- the sidebar continues to use the import and add buttons exactly as before
- a new reusable `AkhConnectionDetailsActionBar` widget owns the export, clone, edit, and delete footer buttons for the selected connection details pane
- the delete button in the new details action bar keeps the labeled destructive styling from ticket `14c`
- `AkhManageConnectionDialog` appends the new details action bar widget instead of constructing those footer buttons inline
- the existing button callback wiring remains unchanged

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/connection_list_action_bar/mod.rs`
  1. Rename the public component wrapper from `AkhConnectionActionBar` to `AkhConnectionListActionBar`.
  2. Update the internal type/subclass names so they match the new sidebar-specific name.
  3. Keep the import and add button behavior unchanged.

- `src/ui/blueprint/manage_connections/connection_list_action_bar/connection_list_action_bar.blp`
  1. Keep the existing sidebar import and add button layout unchanged.
  2. Update the template name or supporting comments if needed so the component reads as the connection list action bar.
  3. Do not add any connection-details footer buttons to this widget.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Update the module exports to expose the renamed sidebar action bar module.
  2. Add exports for the new connection-details action bar module.
  3. Keep the rest of the manage-connections module tree unchanged.

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  1. Update the sidebar to import and construct `AkhConnectionListActionBar`.
  2. Keep the existing import/add callback wiring unchanged.
  3. Keep the sidebar host layout unchanged.

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  1. Remove the inline `build_content_action_footer(...)` button assembly.
  2. Construct and append `AkhConnectionDetailsActionBar` for the selected profile instead.
  3. Connect the new widget's export, clone, edit, and delete callbacks to the existing dialog-level callbacks without changing their behavior.

- `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  1. Create the new reusable connection-details footer widget module.
  2. Define the `AkhConnectionDetailsActionBar` component wrapper and its backing Blueprint template.
  3. Expose the export, clone, edit, and delete buttons plus their callback connectors.

- `src/ui/blueprint/manage_connections/connection_details_action_bar/connection_details_action_bar.blp`
  1. Define the footer layout for the selected connection details actions.
  2. Include the export, clone, edit, and labeled destructive delete buttons.
  3. Keep the footer layout aligned to the right side of the details pane.

### Types, Classes, and Functions

#### Create

- `AkhConnectionDetailsActionBar` in `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  - Kind: class
  - Signature: reusable Blueprint-backed footer widget
  - Visibility/export: exported within the manage-connections module tree
  - Inputs: no constructor arguments, or the smallest constructor needed to build the widget from the Blueprint template
  - Output/return value: a widget that renders the export, clone, edit, and delete buttons
  - Behavior:
    - own the footer button layout
    - expose callback hooks for each action button
    - keep the delete button styled as destructive and labeled `Delete`
  - Errors/exceptions:
    - must not throw
  - Usage:
    - instantiate from `AkhManageConnectionDialog`

#### Update

- `AkhConnectionActionBar` in `src/ui/blueprint/manage_connections/connection_list_action_bar/mod.rs`
  - Kind: class
  - Current signature: `AkhConnectionActionBar`
  - New signature: `AkhConnectionListActionBar`
  - Required changes:
    1. Rename the component to make it clear it belongs to the sidebar connection list.
    2. Update any internal template names or object subclass names to match the new component name.
    3. Preserve the existing import/add button behavior unchanged.
  - Behavior to preserve:
    - the sidebar still exposes the import and add buttons with the same callbacks

- `build_content_action_footer` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: function
  - Current signature: `fn build_content_action_footer(&self, profile: &ConnectionProfile) -> gtk::Box`
  - New signature: removed or replaced by a constructor call to `AkhConnectionDetailsActionBar`
  - Required changes:
    1. Stop manually constructing the export, clone, edit, and delete buttons in the dialog module.
    2. Use the new reusable details action bar widget instead.
    3. Preserve the existing callback wiring and footer placement.
  - Behavior to preserve:
    - the footer still emits the same export, clone, edit, and delete callbacks

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/connection_list_action_bar/mod.rs`
  - Existing test name: `constructs_action_bar_with_import_and_add_buttons`
  - New test name: `constructs_connection_list_action_bar_with_import_and_add_buttons`
  - Test type: unit
  - Required changes:
    1. Rename the test to match the new component name.
    2. Keep the existing import/add callback assertions.
    3. Keep the existing tooltip and button-label assertions unchanged.
  - Expect:
    - the renamed sidebar action bar still constructs the same import/add controls
  - Existing behavior to preserve:
    - the sidebar action bar still triggers the same callbacks

- Test file: `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Existing test name: `constructs_manage_dialog_with_split_view_sidebar_and_content_area`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Assert that the selected-connection footer uses the new connection-details action bar widget.
    2. Keep the existing sidebar selection and connection-summary assertions unchanged.
    3. Keep the existing delete-button visibility assertions from ticket `14c` unchanged.
  - Expect:
    - the manage dialog composes the reusable footer widget instead of assembling the buttons inline
  - Existing behavior to preserve:
    - the manage dialog still shows export, clone, edit, and delete actions for the selected connection

- Test file: `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  - Test name: `constructs_connection_details_action_bar_with_export_clone_edit_and_delete_buttons`
  - Test type: unit
  - Setup:
    - create the new action bar widget
    - connect counters to each callback hook
  - Action:
    - trigger each footer button once
  - Expect:
    - export, clone, edit, and delete callbacks each fire once
    - the delete button uses the `destructive-action` class
    - the delete button shows the trash icon and the `Delete` label
  - Mocks/fixtures:
    - none
  - Existing behavior to preserve:
    - the button order remains export, clone, edit, delete

## Implementation Instructions

1. Rename the sidebar action bar component so its name reflects that it belongs to the connection list sidebar.
2. Create a new reusable details-footer action bar widget for the export, clone, edit, and delete buttons.
3. Move the manage-dialog footer button assembly out of `manage_connection_dialog/mod.rs` and into the new widget.
4. Keep the existing callback wiring unchanged.
5. Update the tests so they prove both the renamed sidebar action bar and the new details action bar work as expected.

## Acceptance Criteria

- [x] The sidebar action bar component is renamed to `AkhConnectionListActionBar`.
- [x] The manage dialog uses a reusable `AkhConnectionDetailsActionBar` widget for the footer actions.
- [x] The footer still exposes export, clone, edit, and delete actions with the same callbacks.
- [x] The delete action remains a labeled destructive button.
- [x] The sidebar import/add action bar behavior remains unchanged.

## Out of Scope

- Do not change the sidebar header layout.
- Do not change the connection-row layout.
- Do not change the delete button styling added in ticket `14c`.
- Do not change the double-click edit behavior.
- Do not change the schema-tab visibility rules.

# Verification

Run these checks after implementing this ticket:

1. Run the focused action-bar and manage-dialog tests:
   `cargo test manage_connections::connection_list_action_bar -- --nocapture`
   `cargo test manage_connections::manage_connection_dialog -- --nocapture`
   - Expect each command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
