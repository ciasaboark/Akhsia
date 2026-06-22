# Ticket: Hide the Schema tab when the connection does not support schemas

Depends on: `tickets/8a-akh-edit-connection-dialog.md`

## Summary

The edit-connection dialog currently always shows the `Schema` tab even for connection types that do not support schemas. That makes the edit shell imply that schema editing is always available, which is incorrect for SQLite profiles and for any other profile that has `supports_schemas` set to `false`.

Update the edit dialog so the `Schema` tab is only visible when the edited connection supports schemas. SQLite profiles should show only the `Connection` tab, while schema-capable profiles should continue to show both tabs.

## Current Behavior

`src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs` always appends the schema editor page and always exposes the `Schema` tab, regardless of the selected profile's `connection_type` or `supports_schemas` flag.

The edit dialog test currently expects two tabs even for a SQLite profile.

## Desired Behavior

Update the edit dialog so that:

- SQLite profiles show only the `Connection` tab
- profiles whose `supports_schemas` flag is `true` show both `Connection` and `Schema`
- profiles whose `supports_schemas` flag is `false` show only `Connection`
- the existing schema editor widget remains unchanged and is still embedded when the tab is visible
- the create-connection dialog's existing schema tab behavior remains unchanged

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs`
  1. Add schema-tab visibility logic that only appends the `Schema` page when the edited profile supports schemas.
  2. Preserve the existing connection editor tab behavior and the existing schema editor widget.
  3. Update the unit test coverage so it checks both the hidden and visible schema-tab cases.

### Types, Classes, and Functions

#### Update

- `AkhEditConnectionDialogContent::new` in `src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs`
  - Kind: function
  - Current signature: `pub(crate) fn new(parent: &gtk::Window, existing_profile: &ConnectionProfile) -> Self`
  - New signature: unchanged
  - Required changes:
    1. Only append the `Schema` notebook page when `existing_profile.supports_schemas` is `true`.
    2. Keep the `Connection` notebook page unchanged.
    3. Keep the schema editor widget construction unchanged.
  - Behavior to preserve:
    - schema-capable profiles still render the schema editor widget in the Schema tab

- `AkhEditConnectionDialogContent::notebook` in `src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs`
  - Kind: function
  - Current signature: `pub(crate) fn notebook(&self) -> gtk::Notebook`
  - New signature: unchanged
  - Required changes:
    1. Continue returning the notebook for test assertions.
    2. Preserve the existing access pattern used by the edit-dialog tests.
    3. Do not change the dialog shell API.
  - Behavior to preserve:
    - callers can still inspect tab counts and labels

### Tests

#### Update

- Test file: `src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs`
  - Existing test name: `constructs_edit_dialog_with_connection_and_schema_tabs`
  - New test name: `constructs_edit_dialog_with_connection_tab_only_for_sqlite_profiles`
  - Test type: unit
  - Required changes:
    1. Update the existing SQLite-profile test to expect only one notebook tab.
    2. Keep the existing window chrome assertion and the SQLite editor prefill assertions unchanged.
    3. Remove the expectation that a Schema tab is present for SQLite.
  - Expect:
    - SQLite profiles only expose the Connection tab
  - Existing behavior to preserve:
    - the dialog still constructs successfully and still shows the SQLite editor widget

#### Create

- Test file: `src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs`
  - Test name: `constructs_edit_dialog_with_schema_tab_for_schema_capable_profiles`
  - Test type: unit
  - Setup:
    - create an ODBC `ConnectionProfile` with `supports_schemas: true`
    - construct the edit dialog with that profile
  - Action:
    - inspect the notebook after construction
  - Expect:
    - the notebook contains both `Connection` and `Schema` tabs
    - the schema editor widget is embedded in the `Schema` tab
  - Mocks/fixtures:
    - a sample ODBC `ConnectionProfile` with `supports_schemas: true`
  - Existing behavior to preserve:
    - the edit dialog still uses the same window chrome and editor wiring

## Implementation Instructions

1. In `src/ui/blueprint/manage_connections/edit_connection_dialog/mod.rs`, stop appending the Schema tab unconditionally.
2. Use the edited profile's `supports_schemas` flag to decide whether the Schema tab should be appended.
3. Update the existing SQLite test so it asserts that only the Connection tab is present for SQLite.
4. Add a second test that proves schema-capable profiles still expose both tabs.
5. Do not change the create-connection dialog in this ticket.

## Acceptance Criteria

- [x] SQLite profiles only show the Connection tab in the edit dialog.
- [x] Schema-capable profiles still show the Schema tab in the edit dialog.
- [x] The schema editor widget is still embedded when the tab is visible.
- [x] The edit-dialog tests cover both the hidden and visible cases.

## Out of Scope

- Do not change the create-connection dialog behavior.
- Do not change the schema editor widget itself.
- Do not change the edit dialog window chrome.
- Do not change the connection editor widgets.
- Do not change the sidebar or manage-dialog shell.

# Verification

Run these checks after implementing this ticket:

1. Run the focused edit-dialog test:
   `cargo test manage_connections::edit_connection_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

3. Manually open the edit dialog for both kinds of profiles:
   - Open the edit dialog for a SQLite profile and confirm only the Connection tab is visible.
   - Open the edit dialog for a schema-capable profile and confirm both Connection and Schema tabs are visible.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
