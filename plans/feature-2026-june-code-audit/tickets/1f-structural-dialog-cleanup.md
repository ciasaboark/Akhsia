# Ticket: Refactor structural dialog warnings

Depends on: `tickets/1b-backend-core-cleanup.md`, `tickets/1c-ui-shell-cleanup.md`, `tickets/1d-page-layout-mechanical-cleanup.md`

## Summary

Address the remaining structural Clippy warnings in the dialog, manage-connections, and shared shell code paths. This ticket covers warnings that are not simple import or variable cleanup, including excessive function-argument counts, very complex type signatures, private-item visibility mismatches, and the deprecated `gtk::ComboBox` usage in the connection selector widgets.

This ticket is intentionally narrower than the mechanical cleanup tickets. It may introduce helper structs or type aliases where needed, but it must preserve the current dialog behavior.

## Current Behavior

The fresh audit run still reports structural warnings in the dialog and manage-connections code:

- several functions take too many arguments
- several callback and template-child signatures have very complex types
- several Blueprint template fields expose a type that is more private than the item that uses it
- the ODBC connection selectors still use the deprecated `gtk::ComboBox`

## Desired Behavior

After this ticket is implemented:

- The listed dialog and manage-connections files should no longer emit the structural warnings this ticket targets.
- The ODBC connection selector should no longer use `gtk::ComboBox`; the implementation should use the modern GTK selector pattern that fits the current model-backed selector behavior.
- Private-item visibility warnings should be resolved by adjusting visibility or by narrowing the exposed types so that the item and the field method use the same accessibility level.
- Dialog behavior must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/import/iqd/mod.rs`
  1. Reduce the argument count of the function(s) reported by Clippy by grouping related parameters into a small helper struct or tuple that is local to this module.
  2. Keep the import-query behavior unchanged.
  3. Preserve the current import workflow and result handling.

- `src/query_execution/connection_manager.rs`
  1. Reduce the argument count of the function(s) reported by Clippy by grouping related parameters into a helper struct or by splitting the logic into a smaller private helper.
  2. Preserve the connection-queue and gate-state logic.
  3. Do not change connection execution semantics.

- `src/ui/manage_connections.rs`
  1. Reduce the argument count of the function(s) reported by Clippy by grouping related dialog inputs into a helper struct or tuple local to this module.
  2. Preserve manage-connections dialog behavior.
  3. Do not change the visible flow of the dialog.

- `src/ui/new_report_dialog.rs`
  1. Reduce the argument count of the function(s) reported by Clippy by grouping the selector and callback state into a private helper struct.
  2. Preserve the report-creation workflow.
  3. Do not change how the dialog selects a report type or connection.

- `src/ui/prompt_editor/mod.rs`
  1. Reduce the argument count of the function(s) reported by Clippy using a small private context struct.
  2. Preserve the prompt-editor behavior.
  3. Do not change prompt editing semantics.

- `src/ui/workspace/mod.rs`
  1. Reduce the argument count of the function(s) reported by Clippy by bundling related overlay or workspace inputs into private helper types.
  2. Replace the deprecated `gtk::ComboBox` usage reported by Clippy with the supported GTK selector pattern used by the surrounding code.
  3. Preserve workspace overlay and query execution behavior.

- `src/ui/workspace/query_execution_card.rs`
  1. Replace the deprecated `gtk::ComboBox` usage reported by Clippy with the supported GTK selector pattern used by the surrounding code.
  2. Preserve query-execution card behavior.
  3. Do not change the card layout or status reporting.

- `src/ui/blueprint/alert_dialog/mod.rs`
  1. Resolve the `AlertDialogButtonState` visibility warnings by making the field or helper visibility match the type exposure used by the template child methods.
  2. Preserve alert-dialog button behavior.
  3. Do not change the dialog button set or labels.

- `src/ui/blueprint/manage_connections/connection_details_action_bar/mod.rs`
  1. Resolve the `ConnectionProfile` visibility warnings by making the field or helper visibility match the type exposure used by the template child methods.
  2. Preserve the action-bar callbacks and button behavior.
  3. Do not change export/clone/edit/delete semantics.

- `src/ui/blueprint/manage_connections/create_connection_dialog/mod.rs`
  1. Resolve the `ConnectionEditorVariant` and `ConnectionProfile` visibility warnings by making the field or helper visibility match the type exposure used by the template child methods.
  2. Preserve connection-creation dialog behavior.
  3. Do not change the editor variant handling.

- `src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs`
  1. Resolve the `ConnectionEditorVariant` and `ConnectionProfile` visibility warnings by making the field or helper visibility match the type exposure used by the template child methods.
  2. Preserve connection-edit dialog behavior.
  3. Do not change the editor variant handling.

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  1. Resolve the `ConnectionProfile` visibility warnings by making the field or helper visibility match the type exposure used by the template child methods.
  2. Preserve the manage-connections dialog callbacks.
  3. Do not change export/clone/edit/delete behavior.

- `src/ui/blueprint/manage_connections/sidebar/mod.rs`
  1. Resolve the `ConnectionProfile` visibility warnings by making the field or helper visibility match the type exposure used by the template child methods.
  2. Preserve sidebar selection behavior.
  3. Do not change sidebar wiring.

- `src/ui/blueprint/manage_connections/sqlite_table_list/mod.rs`
  1. Resolve the `SqliteTableListRowV1` visibility warnings by making the field or helper visibility match the type exposure used by the template child methods.
  2. Preserve SQLite table-list behavior.
  3. Do not change row rendering semantics.

- `src/ui/blueprint/rename_item_dialog/mod.rs`
  1. Reduce the complex type warning by factoring the callback and window handles into a small private helper type.
  2. Preserve rename-dialog behavior.
  3. Do not change rename confirmation semantics.

- `src/state/connection_profile.rs`
  1. Resolve the `ConnectionProfile` visibility warnings by adjusting the relevant field or helper visibility in the consuming items.
  2. Preserve connection-profile data semantics.
  3. Do not change the profile schema or serialization.

- `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  1. Replace the deprecated `gtk::ComboBox` driver selector with a supported GTK selector type that still exposes the existing model-backed driver list.
  2. Update the builder, selector accessors, and helper functions to match the new selector type.
  3. Preserve ODBC driver selection behavior.

- `src/ui/blueprint/manage_connections/create_connection_dialog/create_connection_dialog.blp`
  1. Update the Blueprint template to use the non-deprecated selector widget chosen for the ODBC connection editor.
  2. Preserve the dialog layout and field ordering.
  3. Do not change any labels or placeholder text.

### Types, Classes, and Functions

#### Create

- `DialogContext` in `src/ui/new_report_dialog.rs`
  - Kind: private helper struct
  - Signature: `struct DialogContext { ... }`
  - Visibility/export: not exported
  - Behavior:
    - Bundle the selector state and callback handles needed to reduce the argument count in the large dialog helper(s).
    - Keep the fields private to the module.

- `ConnectionSelectorContext` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: private helper struct
  - Signature: `struct ConnectionSelectorContext { ... }`
  - Visibility/export: not exported
  - Behavior:
    - Hold the model-backed driver-selection state needed to replace the deprecated combo-box constructor/accessor path.
    - Keep the fields private to the module.

#### Update

- `build_driver_selector` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Required changes:
    1. Return the modern GTK selector type chosen for the ticket instead of `gtk::ComboBox`.
    2. Keep the model-backed driver-list behavior unchanged.
    3. Preserve the existing driver selection ordering.

### Tests

#### Update

- Test file: `None`
  - Existing test name: `None`
  - New test name: `None`
  - Test type: other
  - Required changes:
    1. No test source changes are expected for this structural cleanup ticket.
  - Expect:
    - The code should continue to compile and the existing tests should continue to pass.
  - Existing behavior to preserve:
    - All current dialog and connection-management behavior.

## Implementation Instructions

1. Reduce the argument count and type-complexity warnings in the listed files by introducing small private helper structs or type aliases where the warning reports make that necessary.
2. Replace the deprecated `gtk::ComboBox` selector path with the modern GTK selector type chosen for the current model-backed driver list.
3. Resolve the visibility warnings by making the field/helper visibility and the exposed type visibility match.
4. Keep all dialog behavior and callback semantics unchanged.
5. If a warning can only be eliminated by changing the public API in a way that breaks existing callers, stop and notify the user instead of widening the scope.

## Acceptance Criteria

- [ ] The listed dialog and manage-connections files no longer emit the structural warnings targeted by this ticket.
- [ ] The deprecated `gtk::ComboBox` usage in the ODBC selector path has been replaced.
- [ ] The dialog and connection-management tests still pass after the refactor.

## Out of Scope

- Do not change page-layout code.
- Do not change the visible dialog layouts.
- Do not change the semantics of export, clone, edit, or delete actions.
- Do not run rustfmt in this ticket.
- Do not alter behavior that is unrelated to the warning families listed above.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted Clippy check:
   `cargo clippy`
   - Expect the command to complete successfully and for the listed dialog/manage-connections files to be free of the warnings addressed by this ticket.

2. Run the targeted build check:
   `cargo check`
   - Expect the command to complete successfully.

3. Run the dialog and connection-management tests:
   `cargo test`
   - Expect the command to complete successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
