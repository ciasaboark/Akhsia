# Plan: Blueprint Prompt Dialog

Branch: `feature/2026-blueprint-prompt-dialog`
Plan folder: `plans/feature-2026-blueprint-prompt-dialog/`

## Implementation State

Startup checks: complete
Default branch: main
Feature branch: feature/2026-blueprint-prompt-dialog
Started from: 158a802
Completed: f795de0 (tickets 4a, 4b)
Completed: content-change notifications for all prompt widget types (ticket 5a)
Completed: prompt dialog shell with scrolling and resize on content change (ticket 5b)
Completed: title, help, and error chrome for all prompt widget types (ticket 6a)
Completed: prompt dialog initial sizing fixes (ticket 6b)
Completed: prompt value collection and submission on Run Report (ticket 6c)
Completed: fix prompt widget trait recursion (ticket 9a)
Completed: remove unsafe prompt shell callbacks (ticket 9b)
Completed: break prompt shell callback cycle (ticket 9c)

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

Read `plans/feature-2026-blueprint-prompt-dialog/BLUEPRINT_WIDGET_GUIDE.md` before implementing any ticket in this plan.

This plan uses the same GTK composite-template pattern as the other Blueprint plans:

- Put widget logic in `mod.rs`.
- Put the Blueprint template in a sibling `.blp` file.
- Use `gtk::CompositeTemplate`, `TemplateChild`, `klass.bind_template()`, and `obj.init_template()` for Blueprint-backed widgets.
- Keep new prompt widgets under `src/ui/blueprint/prompt_dialog/`.
- Use `#[gtk::test]` for GTK-aware unit tests.

The design reference for this plan is stored at `plans/feature-2026-blueprint-prompt-dialog/prompt_dialog_base.blp`. It is a layout reference only; production code should be split into reusable widgets.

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

### Milestone 1: Build the replacement prompt widgets

Create reusable Blueprint-backed runtime input widgets for the supported prompt types. Each widget owns its own validation rules and reports its own validity state.

- [x] `tickets/1a-string-prompt-widget.md`
- [x] `tickets/1b-number-prompt-widget.md`
- [x] `tickets/1c-date-prompt-widget.md`
- [x] `tickets/1d-time-prompt-widget.md`
- [x] `tickets/1e-date-time-prompt-widget.md`
- [x] `tickets/1f-predefined-values-prompt-widget.md`
- [x] `tickets/1g-string-prompt-widget-edge-cases.md`
- [x] `tickets/1h-number-prompt-widget-edge-cases.md`
- [x] `tickets/1i-date-prompt-widget-edge-cases.md`
- [x] `tickets/1j-time-prompt-widget-edge-cases.md`
- [x] `tickets/1k-date-time-prompt-widget-edge-cases.md`
- [x] `tickets/1l-predefined-values-prompt-widget-edge-cases.md`

### Milestone 2: Build the prompt dialog shell

Create the reusable prompt dialog window shell, including the root `Gtk.Window`, header bar, and the placeholder area for prompt content.

- [x] `tickets/2a-prompt-dialog-shell.md`

### Milestone 3: Wire prompt widget loading and validation

Connect the prompt dialog shell to the runtime widgets, create the correct widget for each prompt type, and keep `Run Report` disabled until every widget reports a valid value.

- [x] `tickets/3a-wire-prompt-widget-loading.md`
- [x] `tickets/3b-gate-run-report-on-validity.md`

### Milestone 4: Fix runtime prompt integration and validation edge cases

Address the review findings that remain in the runtime prompt flow.

- [x] `tickets/4a-wire-prompt-shell-into-app.md`
- [x] `tickets/4b-reject-non-finite-number-input.md`

### Milestone 5: Resize the prompt dialog on content changes

Make the prompt dialog shell react to child widget size changes, cap the window height, and switch to scrolling when the content grows too tall.

- [x] `tickets/5a-prompt-widget-content-change-notifications.md`
- [x] `tickets/5b-resize-prompt-dialog-on-content-change.md`

### Milestone 6: Finish prompt dialog presentation and submission

Polish the runtime prompt window layout and make the Run Report action collect and submit the actual prompt values.

- [x] `tickets/6a-add-prompt-widget-title-help-error-chrome.md`
- [x] `tickets/6b-fix-prompt-dialog-initial-sizing.md`
- [x] `tickets/6c-collect-and-submit-prompt-values-on-run-report.md`

### Milestone 7: Fix prompt dialog dismissal behavior

Make the runtime prompt window close correctly from the native window controls.

- [x] `tickets/7a-allow-prompt-dialog-close-request-to-dismiss.md`

### Milestone 8: Fix prompt dialog chrome and adaptive sizing

Remove the duplicate OS window chrome and make the prompt body choose between a natural-height layout and a scrolling layout based on prompt count.

- [x] `tickets/8a-use-real-window-titlebar-for-prompt-dialog.md`
- [x] `tickets/8b-add-adaptive-prompt-body-scrolling.md`

### Milestone 9: Fix prompt shell safety issues

Remove the runtime safety bugs called out by plan review.

- [x] `tickets/9a-fix-prompt-widget-trait-recursion.md`
- [x] `tickets/9b-remove-unsafe-prompt-shell-callbacks.md`
- [x] `tickets/9c-break-prompt-shell-callback-cycle.md`

### Milestone 10: Fix remaining prompt shell review findings

Remove the last prompt-dialog review findings that can still cause runtime failures or unreliable shell resizing.

- [x] `tickets/10a-fix-prompt-widget-trait-method-collisions.md`
- [x] `tickets/10b-use-shared-prompt-shell-resize-helper.md`
