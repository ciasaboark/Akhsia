# Plan: Blueprint Export Dialog

Branch: `feature/2026-blueprint-export-dialog`
Plan folder: `plans/feature-2026-blueprint-export-dialog/`

## Implementation State

Startup checks: complete
Default branch: main
Feature branch: feature/2026-blueprint-export-dialog
Started from: 9f4ac88d08f568a123cb5ea2852012de5e5b1942

## Implementation Context

- Language: Rust
- Runtime: GTK desktop application
- UI framework: Relm4
- UI toolkit: GTK 4 with Blueprint templates and libadwaita support
- Package manager: Cargo
- Test runner: `cargo test`
- E2E test runner: None
- Build command: `cargo build`
- Unit test command: `cargo test`
- Typecheck command: None
- Lint command: Unknown
- Application entry point: `src/main.rs`
- Main source directory: `src/`
- Test file convention: Module-local `#[cfg(test)]` unit tests in the affected Rust source file unless a ticket explicitly calls for a separate test module

## Blueprint-backed Widget Convention

Read `plans/feature-2026-blueprint-export-dialog/BLUEPRINT_WIDGET_GUIDE.md` before implementing any ticket in this plan.

This plan uses the same GTK composite-template pattern as the other Blueprint plans:

- Put widget logic in `mod.rs`.
- Put the Blueprint template in a sibling `.blp` file.
- Use `gtk::CompositeTemplate`, `TemplateChild`, `klass.bind_template()`, and `obj.init_template()` for Blueprint-backed widgets.
- Keep new export widgets under `src/ui/blueprint/export_dialog/`.
- Use `#[gtk::test]` for GTK-aware unit tests.

The design reference for this plan is stored at `plans/feature-2026-blueprint-export-dialog/export_dialog_base.blp`. It is a layout reference only; production code should be split into reusable widgets.

## Instructions for Implementing Agent

Implement this plan one ticket at a time.

1. Start with the first unchecked ticket listed under the first incomplete milestone.
2. Read only the current ticket file.
3. Do not read ahead to later ticket files unless the current ticket explicitly names another ticket as a dependency.
4. Implement only the changes described in the current ticket.
5. Run the verification steps listed in the current ticket’s `# Verification` section.
6. If every verification step passes, update this README by changing that ticket’s checklist marker from `[ ]` to `[x]`.
7. Move to the next unchecked ticket in the order listed here.
8. Do not skip tickets.
9. Do not implement multiple tickets at once.

If verification fails, do not check off the ticket. Fix the current ticket until its verification steps pass, but only if the fix is within the explicit scope of the current ticket.

If verification cannot be made to pass without going beyond the current ticket, stop work and notify the user.

## Failure Handling

If a verification step fails, fix the failure only if the fix is within the explicit scope of the current ticket.

Do not make unrelated changes to force verification to pass.

Do not delete, disable, or weaken tests unless the current ticket explicitly instructs you to update or remove those specific tests.

Do not delete source files, remove functionality, relax type safety, disable lint rules, or change build/test configuration unless the current ticket explicitly requires it.

If verification cannot be made to pass without going beyond the current ticket, stop and notify the user. Include:

- The ticket file being implemented
- The verification command or manual check that failed
- The failure output or observed failure
- The files you believe would need changes
- Why those changes are outside the current ticket

## Milestones

### Milestone 1: Build the format config panel widgets

Create reusable Blueprint-backed config panels for the CSV and XLSX export formats. PDF is deferred and out of scope for this plan.

- [x] `tickets/1a-csv-export-config-panel.md`
- [x] `tickets/1b-xlsx-export-config-panel.md`
- [x] `tickets/1c-csv-export-config-panel-layout.md`
- [x] `tickets/1d-xlsx-export-config-panel-layout.md`

### Milestone 2: Build the export dialog shell

Create the reusable export dialog window shell, connect it to the shared config panels, and make it resize when the active format changes.

- [x] `tickets/2a-akh-export-dialog-shell.md`
- [x] `tickets/2b-correct-export-dialog-layout.md`
- [x] `tickets/2c-use-export-dialog-artwork.md`

### Milestone 3: Sync format selection and validate the export target

Keep the filename extension in sync with the selected export format and validate the selected folder and filename before export.

- [x] `tickets/3a-sync-format-and-filename-extension.md`
- [x] `tickets/3b-add-export-preflight-validation.md`

### Milestone 4: Finish the browse and export flows

Add folder browsing, overwrite confirmation, and the actual export action with error handling that keeps the export dialog open on failure.

- [x] `tickets/4a-implement-export-folder-browse.md`
- [x] `tickets/4b-add-export-overwrite-prompt.md`
- [x] `tickets/4c-wire-export-submit-and-error-handling.md`

### Milestone 5: Recalculate dialog height after content changes

Reset the export dialog to its natural height and ask GTK to renegotiate size whenever the active config panel or inline validation rows change the dialog contents.

- [x] `tickets/5b-merge-export-validation-message-rows.md`
- [x] `tickets/5a-resize-export-dialog-on-content-change.md`

### Milestone 6: Reveal the exported file after success

Add optional post-export file-manager reveal support that runs only after a successful export when the user has enabled the Reveal checkbox.

- [x] `tickets/6a-reveal-exported-file.md`
- [x] `tickets/6b-show-export-spinner.md`
- [x] `tickets/6c-parent-overwrite-prompt-to-export-dialog.md`
- [x] `tickets/6d-persist-export-dialog-settings.md`
- [x] `tickets/6e-store-export-panel-key-values.md`

### Milestone 7: Gate export on panel validity

Keep the export action disabled until the active config panel, selected folder, and filename are all valid, and show inline CSV custom-delimiter validation feedback when needed.

- [x] `tickets/7a-gate-export-on-panel-validity.md`

### Milestone 8: Resize on config panel notifications

Request a dialog resize whenever the active config panel emits a change notification so hidden or shown controls do not leave the window at the wrong height.

- [x] `tickets/8a-resize-on-config-notify.md`

### Milestone 9: Move export controls into the titlebar

Refactor the export dialog shell so the Reveal checkbox and Export button live in a custom titlebar with the close button and centered title.

- [ ] `tickets/9a-custom-titlebar-export-controls.md`

### Milestone 10: Export asynchronously

Move the actual export work off the GTK main thread so the export dialog can keep animating while large files are written.

- [x] `tickets/10a-async-export-workflow.md`
- [x] `tickets/10b-disable-export-dialog-controls-while-busy.md`

### Milestone 11: Keep CSV snapshots raw

Preserve the CSV panel's raw keyed snapshot even when the current option combination is invalid, and keep validation separate from snapshotting.

- [x] `tickets/11a-raw-csv-panel-snapshots.md`
