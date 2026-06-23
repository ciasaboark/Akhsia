# Plan: Reusable Blueprint Alert Dialog

Branch: `feature/2026-blueprint-alert-dialog`
Plan folder: `plans/feature-2026-blueprint-alert-dialog/`

## Implementation Context

- Language: Rust
- Runtime: GTK desktop application
- UI framework: Relm4
- UI toolkit: GTK 4 with Blueprint templates and libadwaita support through `relm4`
- Package manager: Cargo
- Test runner: `cargo test`
- E2E test runner: None
- Build command: `cargo build`
- Unit test command: `cargo test`
- Typecheck command: None
- Lint command: Unknown
- Application entry point: `src/main.rs`
- Main source directory: `src/`
- Test file convention: Module-local `#[cfg(test)]` unit tests in the affected Rust source file unless the ticket explicitly calls for a separate test module

## Instructions for Implementing Agent

Implement this plan one ticket at a time.

1. Start with the first unchecked ticket listed under the first incomplete milestone.
2. Open and read only that ticket file.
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

### Milestone 1: Reusable alert dialog shell

Create one reusable Blueprint-backed alert dialog component that can host simple Pango-markup messages or caller-supplied custom body widgets, and that can add, remove, and reassign cancel, primary, and secondary footer buttons.

- [x] `tickets/1a-create-reusable-alert-dialog.md`

### Milestone 2: Convert destructive confirmations to the discard dialog

Replace the remaining delete confirmation dialogs with the existing reusable discard dialog so destructive actions share the same warning and button behavior.

- [x] `tickets/2a-convert-manage-connections-delete-confirmation.md`
- [x] `tickets/2b-convert-manage-prompts-delete-confirmation.md`
- [ ] `tickets/2c-convert-query-delete-confirmation.md`
