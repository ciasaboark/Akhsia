# Plan: Blueprint Manage Connections

Branch: `feature/2026-blueprint-manage-connections`
Plan folder: `plans/feature-2026-blueprint-manage-connections/`

## Implementation state

Startup checks: complete
Default branch: main
Feature branch: feature/2026-blueprint-manage-connections
Started from: c494533e9a938e19c99d6c3adf8e1b44bf846018

## Implementation Context

- Language: Rust
- Runtime: GTK 4 with relm4
- UI framework: relm4
- UI toolkit: GTK 4 / libadwaita
- Package manager: Cargo
- Test runner: `cargo test`
- E2E test runner: None
- Build command: `cargo build`
- Unit test command: `cargo test`
- Typecheck command: None
- Lint command: Unknown
- Application entry point: `src/main.rs`
- Main source directory: `src`
- Test file convention: Unit tests live next to the code they exercise in `#[cfg(test)] mod tests` blocks or module-local test modules.

## Instructions for Implementing Agent

Implement this plan one ticket at a time.

1. Start with the first unchecked ticket listed under the first incomplete milestone.
2. Before opening any ticket, read `BLUEPRINT_WIDGET_GUIDE.md` in this plan folder and follow it for Blueprint template structure, widget composition, and Blueprint test conventions.
3. Open and read only that ticket file.
4. Do not read ahead to later ticket files unless the current ticket explicitly names another ticket as a dependency.
5. Implement only the changes described in the current ticket.
6. Run the verification steps listed in the current ticket’s `# Verification` section.
7. If every verification step passes, update this README by changing that ticket’s checklist marker from `[ ]` to `[x]`.
8. Move to the next unchecked ticket in the order listed here.
9. Do not skip tickets.
10. Do not implement multiple tickets at once.

If verification fails, do not check off the ticket. Fix the current ticket until its verification steps pass, but only if the fix is within the explicit scope of the current ticket.

If verification cannot be made to pass without going beyond the current ticket, stop work and notify the user.

## Failure Handling

If a verification step fails, fix the failure only if the fix is within the explicit scope of the current ticket.

Do not make unrelated changes to force verification to pass.

Do not delete, disable, or weaken tests unless the current ticket explicitly instructs you to update or remove those specific tests.

Do not delete source files, remove functionality, relax type safety, disable lint rules, or change build/test configuration unless the current ticket explicitly requires it.

If verification cannot be made to pass without going beyond the current ticket, stop work and notify the user. Include:

- The ticket file being implemented
- The verification command or manual check that failed
- The failure output or observed failure
- The files you believe would need changes
- Why those changes are outside the current ticket

## Milestones

### Milestone 1: Build the reusable schema editor

Create a Blueprint-backed schema editor widget that can be embedded in later edit/create dialogs.

- [x] `tickets/1a-akh-connection-schema-editor.md`

### Milestone 2: Build the SQLite connection editor

Create the Blueprint-backed SQLite editor variant for the connection tab.

- [x] `tickets/2a-akh-sqlite-connection-editor.md`

### Milestone 3: Build the ODBC connection editor

Create the Blueprint-backed ODBC editor variant for the connection tab in two steps: first the boxed-list shell, then the dynamic field wiring.

- [x] `tickets/3a-akh-odbc-connection-editor.md`
- [x] `tickets/3b-akh-odbc-connection-editor-dynamic-fields.md`

### Milestone 4: Build the SQLite connection display widget

Create the Blueprint-backed read-only display widget for SQLite connections.

- [x] `tickets/4a-akh-sqlite-connection-display.md`

### Milestone 5: Build the ODBC connection display widget

Create the Blueprint-backed read-only display widget for ODBC connections.

- [x] `tickets/5a-akh-odbc-connection-display.md`

### Milestone 6: Build the connection list row

Create the reusable list row widget used in the manage-connections sidebar.

- [x] `tickets/6a-akh-connection-list-row.md`

### Milestone 7: Build the connection sidebar

Create the Blueprint-backed sidebar that lists connections and exposes import/add actions.

- [x] `tickets/7a-akh-connection-sidebar.md`

### Milestone 8: Build the edit connection dialog shell

Create the Blueprint-backed shell for editing an existing connection.

- [x] `tickets/8a-akh-edit-connection-dialog.md`

### Milestone 9: Build the create connection dialog shell

Create the Blueprint-backed shell for creating a new connection.

- [x] `tickets/9a-akh-create-connection-dialog.md`

### Milestone 10: Build the manage connection dialog shell

Create the top-level Blueprint-backed manage-connections window wrapper in two steps: first the split-view shell, then the action wiring and manage-window replacement.

- [x] `tickets/10a-akh-manage-connection-dialog.md`
- [x] `tickets/10b-akh-manage-connection-dialog-actions.md`

### Milestone 11: Extract the shared connection action bar

Create the reusable import/add action bar used by the sidebar and top-level manage shell.

- [x] `tickets/11a-akh-connection-action-bar.md`

### Milestone 12: Fix the Adw manage-dialog content attachment

Replace the unsupported `gtk_window_set_child()` path on the Adw manage dialog with the supported Adw content attachment API.

- [x] `tickets/12a-fix-adwwindow-content-attachment.md`

### Milestone 13: Replace the manage-dialog Adw toplevel with GTK

Switch the manage-connections shell back to a GTK toplevel window so the platform can draw the native window controls while keeping the Blueprint split-view content inside the window.

- [x] `tickets/13a-fix-manage-dialog-gtk-window-shell.md`

### Milestone 14: Polish the manage sidebar interactions

Refine the manage-connections sidebar and footer actions so the header reads naturally, the connection rows fill the available width, the delete action is visually obvious, and double-clicking a connection opens the editor.

- [x] `tickets/14a-sidebar-header-actions-right-aligned.md`
- [x] `tickets/14b-connection-row-full-width-padding.md`
- [x] `tickets/14c-delete-button-text-icon-style.md`
- [x] `tickets/14d-rename-list-action-bar-and-extract-details-actions.md`
- [x] `tickets/14e-double-click-connection-opens-edit.md`
- [x] `tickets/14f-hide-schema-tab-when-unsupported.md`
- [x] `tickets/14g-odbc-display-top-section-grid-layout.md`
- [x] `tickets/14h-sqlite-table-size-grid-layout.md`
- [x] `tickets/14i-extract-sqlite-table-list-widget.md`
- [x] `tickets/14j-reuse-sqlite-table-list-widget.md`
- [x] `tickets/14k-add-sqlite-header-size-states.md`
- [x] `tickets/14l-unify-edit-request-events.md`
- [x] `tickets/14m-stop-rebuilding-sidebar-rows-on-selection.md`
