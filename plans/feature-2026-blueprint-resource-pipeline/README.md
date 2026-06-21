# Plan: Blueprint Resource Pipeline

Branch: `feature/2026-blueprint-resource-pipeline`
Plan folder: `plans/feature-2026-blueprint-resource-pipeline/`

## Implementation state

Startup checks: complete
Default branch: main
Feature branch: feature/2026-blueprint-resource-pipeline
Started from: main

## Implementation Context

- Language: Rust
- Runtime: Native desktop application
- UI framework: relm4
- UI toolkit: GTK4
- Package manager: Cargo
- Test runner: `cargo test`
- E2E test runner: None
- Build command: `cargo build`
- Unit test command: `cargo test`
- Typecheck command: None
- Lint command: Unknown
- Application entry point: `src/main.rs`
- Main source directory: `src/`
- Test file convention: in-module `#[cfg(test)]` unit tests, plus any needed integration tests under `tests/`

## Blueprint-backed Widget Convention

Use this plan's Blueprint-backed widget pattern as the shared reference for every later ticket that introduces a `.blp` file.

- Define Blueprint-backed widgets with GTK composite templates, not with `relm4::view!`.
- Use `#[derive(gtk::CompositeTemplate)]` on the GTK subclass implementation.
- Reference Blueprint files with `#[template(file = "...")]`, using a path relative to the crate root (`CARGO_MANIFEST_DIR`).
- Import template children with `gtk::TemplateChild`.
- Bind templates with `klass.bind_template()` and initialize them with `obj.init_template()`.
- Keep the widget logic in `mod.rs`, the template in `.blp`, and optional component-local styles in `styles.css`.
- Write `.blp` files in Blueprint DSL syntax, not XML template markup.
- Make the Blueprint `template` class name and the `#[template_child]` field ids match exactly.
- Do not add a custom build.rs pipeline just to compile `.blp` files; the GTK Blueprint feature path handles template compilation for this plan.
- For GTK-using unit tests in this plan, use `#[gtk::test]` instead of calling `gtk::init()` manually inside the test body.
- For the smoke-test widget, verify the `.blp` file is actually referenced by the widget implementation; a Relm4 `widget_template` example is not sufficient for this plan.

## Blueprint Widget Organization

Keep Blueprint-backed widgets separate from legacy widgets until this plan explicitly says to flip the directory layout.

- New Blueprint widgets for this plan live under `src/ui/blueprint/`.
- Legacy widgets stay in their existing locations for now.
- Later plans may move legacy widgets into `src/ui/legacy/` after enough of the UI has been converted.

## Instructions for Implementing Agent

Implement this plan one ticket at a time.

1. Start with the first unchecked ticket listed under the first incomplete milestone.
2. Open and read only that ticket file.
3. Do not read ahead to later ticket files unless the current ticket explicitly names another ticket as a dependency.
4. Implement only the changes described in the current ticket.
5. Keep each ticket to at most three related changes total. If a ticket needs more than three related changes, split it before implementation instead of expanding the scope.
6. Run the verification steps listed in the current ticket's `# Verification` section.
7. If every verification step passes, update this README by changing that ticket's checklist marker from `[ ]` to `[x]`.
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

If verification cannot be made to pass without going beyond the current ticket, stop and notify the user. Include:

- The ticket file being implemented
- The verification command or manual check that failed
- The failure output or observed failure
- The files you believe would need changes
- Why those changes are outside the current ticket

## Milestones

### Milestone 1: Blueprint template pipeline foundation

Set up the build-time and runtime plumbing needed for Blueprint-backed widgets. This milestone only establishes the template pipeline and a smoke test; later plans will convert the actual UI sections.

- [x] `tickets/1a-enable-blueprint-template-pipeline.md`
- [x] `tickets/1b-blueprint-template-smoke-test.md`
- [x] `tickets/1c-correct-blueprint-smoke-test.md`

### Milestone 2: Convert the first reusable dialog widget

Add the first production Blueprint-backed dialog widget and route one existing runtime error dialog through it so the app uses the new layout path during normal execution.

- [x] `tickets/2a-create-akh-error-dialog-widget.md`
- [x] `tickets/2b-adjust-akh-error-dialog-layout.md`
- [x] `tickets/2c-convert-about-and-app-error-dialogs.md`
- [x] `tickets/2d-convert-manage-connections-error-dialog.md`
- [x] `tickets/2e-add-error-dialog-escape-close.md`

### Milestone 3: Convert the first interactive Blueprint dialog

Add a reusable Blueprint-backed rename dialog and route the query rename flow through it.

- [x] `tickets/3a-create-akh-rename-item-dialog.md`
- [x] `tickets/3b-wire-query-rename-dialog.md`
- [x] `tickets/3c-add-rename-dialog-return-key-and-dirty-state.md`

### Milestone 4: Convert the reusable discard dialog family

Add a reusable Blueprint-backed discard dialog and route each existing unsaved-changes flow through it.

- [x] `tickets/4a-create-akh-discard-dialog.md`
- [x] `tickets/4b-wire-report-editor-discard-dialog.md`
- [x] `tickets/4c-wire-single-report-dirty-dialog.md`
- [x] `tickets/4d-wire-exit-dirty-dialog.md`

### Milestone 5: Review remediation follow-up

The implementation is functionally complete, but these review follow-up tickets are required before the plan can be closed out cleanly.

- [x] `tickets/4e-restore-dirty-report-prompt-text.md`
- [x] `tickets/4f-move-discard-dialog-escape-handler-to-window.md`
- [x] `tickets/4g-reject-empty-rename-strings-in-dialog.md`

## Plan completion

All review remediation tickets have been completed:

- Restored the report-specific dirty prompt text in `show_dirty_report_dialog`
- Moved discard-dialog Escape handling to the dialog window
- Rejected empty rename strings in the rename dialog

The `feature/2026-blueprint-resource-pipeline` branch is ready for final merge.
