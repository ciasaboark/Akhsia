# Ticket: Move the ODBC editor dynamic field logic into the Blueprint widget

Depends on: `tickets/3a-akh-odbc-connection-editor.md`

## Summary

Move the current ODBC dynamic field generation and rebuild logic out of `src/ui/manage_connections.rs` and into the reusable `AkhOdbcConnectionEditor` widget. This ticket makes the editor widget fully functional by wiring the driver selector, auth-mode selector, dynamic field rows, and validation behavior into the Blueprint-backed shell created by the previous ticket.

## Current Behavior

`src/ui/manage_connections.rs` currently owns the ODBC field template helpers, the dynamic field rebuild logic, the current value capture helper, the driver selector helper, and the validation updater. Those helpers are still used by the imperative edit dialog path.

## Desired Behavior

Update the ODBC editor so that it:

- owns the ODBC field template helpers
- rebuilds the dynamic field rows inside the Blueprint widget when the driver or auth mode changes
- preserves the current required-field, password-mask, and Snowflake-authentication behavior
- keeps the current field validation behavior unchanged
- no longer depends on the old dynamic-field helper implementations in `src/ui/manage_connections.rs`

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  1. Move the ODBC field-template helper logic from `src/ui/manage_connections.rs` into this module as private helpers.
  2. Move the dynamic field rebuild and validation updater logic into this module.
  3. Make the widget own the current field values and dynamic row rebuilding behavior.
  4. Add unit tests for driver switching, auth-mode switching, and required-field validation.

- `src/ui/blueprint/manage_connections/odbc_connection_editor/odbc_connection_editor.blp`
  1. Keep the shell layout unchanged from the previous ticket.
  2. Bind any additional template children needed by the dynamic field host.

- `src/ui/manage_connections.rs`
  1. Remove the ODBC dynamic field helper functions that moved into the widget module.
  2. Keep the rest of the connection editor flow unchanged.
  3. Preserve the existing save-time validation behavior.

### Types, Classes, and Functions

#### Create

- `ConnectionFieldKind` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: enum
  - Visibility/export: private to the widget module
  - Purpose: describe whether one field row is a text entry, file path, or choice selector

- `ConnectionFieldTemplate` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: struct
  - Visibility/export: private to the widget module
  - Purpose: describe one dynamic ODBC field and its display metadata

- `DialogFieldWidget` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: enum
  - Visibility/export: private to the widget module
  - Purpose: store the live GTK widgets or values for one ODBC field row

- `selected_driver_name` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: read the current driver selector value

- `build_driver_selector` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: create and populate the driver selector used by the widget

- `build_connection_editor_validation_updater` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: update the save button sensitivity as the dynamic fields change

- `current_field_values` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: capture the current ODBC field values before a rebuild

- `editor_profile_from_controls` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: produce a draft `ConnectionProfile` from the current editor controls

- `field_templates_for_driver` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: return the current field templates for the selected driver and auth mode

- `snowflake_auth_fields` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: return the extra Snowflake auth-mode fields for the selected auth mode

- `text_field_template` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: build one text-field template entry

- `choice_field_template` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: build one choice-field template entry

- `rebuild_dynamic_fields` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: rebuild the dynamic field rows for the currently selected driver or auth mode

- `template_choice_index` in `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Kind: function
  - Purpose: map a choice-field template to the matching combo-box index

#### Update

- `src/ui/manage_connections.rs`
  - Kind: helper module
  - Required changes:
    1. Remove the ODBC dynamic field helper definitions after moving them into the widget module.
    2. Keep the imperative add/edit flow working until the editor shell ticket consumes the widget.
    3. Do not change the SQLite helpers in this ticket.

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/odbc_connection_editor/mod.rs`
  - Existing test name: `constructs_odbc_connection_editor_with_static_rows_and_dynamic_host`
  - New test name: `constructs_odbc_connection_editor_with_dynamic_rows_for_selected_driver`
  - Test type: unit
  - Required changes:
    1. Add assertions that the widget renders the dynamic field rows for a chosen driver.
    2. Add assertions that driver changes rebuild the field rows.
    3. Add assertions that required dynamic fields still block invalid saves.
  - Expect:
    - the widget shows the correct dynamic field rows for the selected driver
    - the field rows rebuild when the driver changes
    - required fields continue to validate
  - Existing behavior to preserve:
    - the widget can still be instantiated in a GTK unit test

## Implementation Instructions

1. Move the ODBC dynamic-field helper logic from `src/ui/manage_connections.rs` into the Blueprint widget module.
2. Wire the widget so the driver selector and auth-mode selector rebuild the dynamic field rows.
3. Preserve the current field rules and validation behavior exactly.

## Acceptance Criteria

- [x] The ODBC editor owns the dynamic field helper logic.
- [x] Driver or auth-mode changes rebuild the dynamic field rows inside the widget.
- [x] Required-field validation still works for the ODBC editor.
- [x] The widget tests cover dynamic row rebuild behavior.

## Out of Scope

- Do not wire the ODBC editor into the dialog shell yet.
- Do not change the SQLite editor widget.
- Do not change the display widgets.
- Do not change the manage window shell.

# Verification

Run these checks after implementing this ticket:

1. Run the focused ODBC editor tests:
   `cargo test manage_connections::odbc_connection_editor -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
