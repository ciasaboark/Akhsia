# Ticket: Create the reusable AkhManageConnectionDialog shell

Depends on: `tickets/9a-akh-create-connection-dialog.md`

## Summary

Create the top-level Blueprint-backed manage-connections window wrapper. This ticket only builds the window shell and the split-view composition. The action wiring and manage-window replacement will move to the next ticket.

## Current Behavior

`src/ui/manage_connections.rs` currently builds the entire manage-connections window imperatively inside `show_manage_connections_window` and `refresh_connections_ui`. The current window uses `gtk::Window` and `gtk::Paned`, manually rebuilds the left list and right detail panel, and owns the import/add button wiring directly.

## Desired Behavior

Add a reusable `AkhManageConnectionDialog` widget that:

- uses standard platform window chrome, not a custom titlebar
- uses `relm4::adw` in Rust with `Adw.Window` and `Adw.NavigationSplitView` in the Blueprint shell
- shows the `Connections` sidebar with the existing connection list
- shows the selected connection summary in the content area
- preserves the current selection behavior when the active connection changes
- remains reusable as the top-level manage-connections shell

## Implementation Inventory

### Files to Change

- `src/ui/blueprint/mod.rs`
  1. Export the manage-connections Blueprint module tree if it is not already exported by earlier tickets.

- `src/ui/blueprint/manage_connections/mod.rs`
  1. Export the manage-dialog submodule.

- `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  1. Create the `AkhManageConnectionDialog` Blueprint widget wrapper.
  2. Host `AkhConnectionSidebar` and the read-only connection display widget in the split view.
  3. Add unit tests for the split-view layout and selection wiring.

- `src/ui/blueprint/manage_connections/manage_connection_dialog/manage_connection_dialog.blp`
  1. Define the manage dialog shell layout in Blueprint DSL.
  2. Include the `Adw.NavigationSplitView` sidebar and content pages.
  3. Bind the template children needed by the Rust wrapper.

- `Cargo.toml`
  1. Enable the `libadwaita` feature on `relm4` so the Rust code can use `relm4::adw`.

- `src/ui/manage_connections.rs`
  1. Keep the current imperative manage-window code in place for the next ticket.
  2. Do not move the import/add/clone/delete/export handlers yet.
  3. Do not change the edit/create dialog wiring yet.

### Types, Classes, and Functions

#### Create

- `AkhManageConnectionDialog` in `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Kind: GTK subclass / top-level window wrapper
  - Signature: `pub(crate) struct AkhManageConnectionDialog`
  - Visibility/export: exported through the manage-connections Blueprint module tree
  - Inputs:
    - the current connection-profile list
    - the next available connection id
    - the parent window
  - Output/return value: a Blueprint-backed manage-connections window
  - Behavior:
    - uses `Adw.NavigationSplitView`
    - shows the sidebar and selected connection content
    - preserves the current selection behavior
  - Errors/exceptions: Must not throw

### Tests

#### Create

- Test file: `src/ui/blueprint/manage_connections/manage_connection_dialog/mod.rs`
  - Test name: `constructs_manage_dialog_with_split_view_sidebar_and_content_area`
  - Test type: unit
  - Setup:
    - initialize GTK with `#[gtk::test]`
    - create a small list of sample connection profiles
  - Action:
    - construct `AkhManageConnectionDialog`
  - Expect:
    - the dialog contains an `Adw.NavigationSplitView`
    - the sidebar shows the `Connections` title and action buttons
    - the content area shows the selected connection summary
  - Mocks/fixtures:
    - a small sample list of SQLite and ODBC profiles
  - Existing behavior to preserve:
    - the manage dialog can be instantiated without opening a separate edit dialog first

## Implementation Instructions

1. Create the top-level manage-connections shell under the new Blueprint manage-connections module tree.
2. Replace the imperative `gtk::Window` + `gtk::Paned` construction with an `Adw.Window` and `Adw.NavigationSplitView`.
3. Keep the existing selection flow intact.

## Acceptance Criteria

- [x] `AkhManageConnectionDialog` exists as a Blueprint-backed window wrapper.
- [x] The shell uses `Adw.NavigationSplitView`.
- [x] The sidebar and content area preserve the current selection behavior.
- [x] The dialog can be instantiated in a GTK unit test.

## Out of Scope

- Do not extract the shared action bar helper yet.
- Do not change the edit or create dialog shells.
- Do not change the connection editor widgets.
- Do not remove existing manage-connections state helpers unless the shell requires a direct replacement.

# Verification

Run these checks after implementing this ticket:

1. Run the focused manage-dialog tests:
   `cargo test manage_connections::manage_connection_dialog -- --nocapture`
   - Expect the command to exit successfully.

2. Build the project:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
