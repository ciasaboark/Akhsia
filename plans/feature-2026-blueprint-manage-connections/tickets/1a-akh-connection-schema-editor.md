# Ticket: Create the reusable AkhConnectionSchemaEditor widget

Depends on: None

## Summary

Create a Blueprint-backed schema editor widget that can be embedded in later connection edit/create dialogs. The widget should preserve the current schema-management behavior from `src/ui/manage_connections/schemas.rs`, but its visible layout must come from a `.blp` template instead of the current imperative GTK layout code.

## Current Behavior

`src/ui/manage_connections/schemas.rs` currently builds the schema-management panel imperatively through `build_manager_panel` and returns `SchemaManagerPanel`. The panel contains the `Schemas` heading, the select-all/select-none/refresh/add buttons, the schema list, and the status label. Later dialogs embed that GTK-built panel directly.

## Desired Behavior

Add a reusable `AkhConnectionSchemaEditor` widget that:

- renders the `Schemas` title in the widget template
- renders the existing select-all, select-none, refresh, and add buttons
- renders the schema list container and the bottom status label
- preserves the current schema selection, refresh, add, delete, and status behavior
- keeps the existing `SchemaUiContext` data flow unchanged
- remains reusable as a standalone widget for the Schema tab in later dialogs

The current schema mutation and refresh logic should remain in `src/ui/manage_connections/schemas.rs`; only the visible widget shell should move into Blueprint.

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the new manage-connections Blueprint module tree.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Create the manage-connections Blueprint module namespace.
  2. Export the schema editor submodule.

- `src/ui/blueprint/manage_connections/schema_editor/mod.rs`
  1. Create the `AkhConnectionSchemaEditor` Blueprint widget wrapper.
  2. Preserve the existing schema panel behavior through methods equivalent to `refresh_if_needed()` and `rebuild()`.
  3. Add unit tests for the widget layout and button wiring.

- `src/ui/blueprint/manage_connections/schema_editor/schema_editor.blp`
  1. Define the schema editor layout in Blueprint DSL.
  2. Include the `Schemas` title, the toolbar buttons, the schema list container, and the status label.
  3. Bind every template child needed by the Rust wrapper.

- `src/ui/manage_connections/schemas.rs`
  1. Update the existing schema-panel construction path to instantiate `AkhConnectionSchemaEditor`.
  2. Keep the schema refresh and mutation helpers unchanged unless they must move to satisfy the new widget wrapper.
  3. Preserve the existing `SchemaUiContext` shape.

### Types, Classes, and Functions

#### Create

- `AkhConnectionSchemaEditor` in `src/ui/blueprint/manage_connections/schema_editor/mod.rs`
  - Kind: GTK subclass / widget wrapper
  - Signature: `pub(crate) struct AkhConnectionSchemaEditor`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs: `profile_id: u64` and the existing `SchemaUiContext`
  - Output/return value: a Blueprint-backed schema editor widget
  - Behavior:
    - shows the schema toolbar and status area
    - preserves the current schema management actions
    - stays usable as a reusable widget in later dialogs
  - Errors/exceptions: Must not throw

#### Update

- `build_manager_panel` in `src/ui/manage_connections/schemas.rs`
  - Kind: function
  - Current signature: `pub(super) fn build_manager_panel(profile_id: u64, context: SchemaUiContext) -> SchemaManagerPanel`
  - New signature: return the new `AkhConnectionSchemaEditor` widget
  - Required changes:
    1. Instantiate the Blueprint-backed widget instead of the old imperative panel shell.
    2. Preserve the existing schema refresh and mutation behavior.
    3. Keep existing call sites working without changing their caller-side logic in this ticket.

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/schema_editor/mod.rs`
  - Test name: `constructs_schema_editor_with_toolbar_and_status_label`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - create a minimal `SchemaUiContext` with empty connection profiles and placeholder child widgets
  - Action:
    - construct `AkhConnectionSchemaEditor`
  - Expect:
    - the widget contains a `Schemas` title
    - the select-all, select-none, refresh, and add controls are present
    - the status label exists
  - Mocks/fixtures:
    - an empty profile list and dummy `gtk::Box` children for the context
  - Existing behavior to preserve:
    - the widget can be instantiated without a real connection database

## Implementation Instructions

1. Create the Blueprint module tree under `src/ui/blueprint/manage_connections/`.
2. Move the schema-panel shell into the new `AkhConnectionSchemaEditor` widget.
3. Keep the schema mutation and refresh logic in `src/ui/manage_connections/schemas.rs` unless it must move to support the new widget wrapper.
4. Preserve the current schema-management behavior and button actions.
5. Add tests that assert the widget shell exists and is wired correctly.

## Acceptance Criteria

- [ ] `AkhConnectionSchemaEditor` exists as a Blueprint-backed widget.
- [ ] The widget renders the current schema toolbar, list, and status label.
- [ ] The existing schema-management actions still work through the new widget shell.
- [ ] The widget can be instantiated in a GTK unit test.

## Out of Scope

- Do not rewire the edit/create dialogs yet.
- Do not rewrite the schema mutation and discovery logic unless needed to preserve behavior.
- Do not build the manage-connections window shell yet.
- Do not change unrelated connection editor behavior.

# Verification

Run these checks after implementing this ticket:

1. Run the focused schema-editor tests:
   `cargo test manage_connections::schema_editor -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
