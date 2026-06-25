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
- [x] `tickets/2c-convert-query-delete-confirmation.md`

### Milestone 3: Make discard-dialog Escape closing opt-in

Add an explicit builder flag for Escape-to-close on the discard dialog, verify the Escape listener actually closes the dialog when enabled, and update the current discard-dialog callers to opt in.

- [x] `tickets/3a-discard-dialog-escape-toggle.md`
- [x] `tickets/3b-fix-discard-dialog-escape-behavior.md`
- [x] `tickets/3c-enable-discard-dialog-escape-call-sites.md`

### Milestone 4: Strengthen error-dialog Escape tests

Replace the weak error-dialog Escape coverage with tests that simulate real Escape keypresses, so the enabled and disabled states are both proven in practice.

- [x] `tickets/4a-error-dialog-escape-keypress-enabled.md`
- [x] `tickets/4b-error-dialog-escape-keypress-disabled.md`

### Milestone 5: Add optional Escape closing to the alert dialog

Give the reusable alert dialog the same opt-in Escape-to-close behavior as the error dialog, defaulting to disabled and covering both the enabled and disabled keypress paths with unit tests.

- [x] `tickets/5a-alert-dialog-escape-toggle.md`
- [x] `tickets/5b-alert-dialog-escape-keypress-enabled.md`
- [x] `tickets/5c-alert-dialog-escape-keypress-disabled.md`

### Milestone 6: Convert remaining simple dialogs to reusable wrappers

Replace the remaining simple hand-built dialogs with the reusable discard and alert dialogs, one conversion per ticket.

- [x] `tickets/6a-convert-page-set-delete-dialog.md`
- [x] `tickets/6b-convert-missing-connection-warning.md`
- [x] `tickets/6c-convert-page-size-conversion-warning.md`
- [x] `tickets/6d-convert-unit-system-conversion-warning.md`
- [x] `tickets/6e-convert-validation-choice-dialog.md`

### Milestone 7: Remediate reusable dialog regressions

Fix the remaining behavior gaps in the reusable dialog wrappers before treating this plan as complete.

- [x] `tickets/7a-close-alert-dialog-after-actions.md`
- [x] `tickets/7b-normalize-escape-listener-contract.md`
- [x] `tickets/7c-strengthen-alert-dialog-close-test.md`
- [x] `tickets/7d-finalize-escape-listener-forwarding.md`
- [x] `tickets/7e-align-escape-handler-with-helper.md`
- [x] `tickets/7f-restore-discard-dialog-content.md`

### Milestone 8: Fix remaining GTK test harness failures

Clean up the remaining GTK unit tests that still rely on unsafe initialization patterns or that can abort the suite when run alongside other GTK tests.

- [x] `tickets/8a-fix-connection-list-row-double-click-test.md`
- [x] `tickets/8b-fix-connection-details-action-bar-test.md`

### Milestone 9: Fix the remaining manage-connections GTK harness failures

Remove the remaining GTK tests in the manage-connections Blueprint widgets that still initialize GTK manually so the full unit suite can run without aborting on the main thread.

- [x] `tickets/9a-fix-sidebar-test-harness.md`
- [x] `tickets/9b-fix-manage-connection-dialog-test-harness.md`
- [x] `tickets/9c-fix-sidebar-double-click-test-harness.md`

### Milestone 10: Remediate branch review findings

Fix the remaining branch-level correctness and cleanliness issues called out during review.

- [x] `tickets/10a-fix-validation-choice-dialog-close-target.md`
- [x] `tickets/10b-remove-error-dialog-debug-logging.md`

### Milestone 11: Harden alert-dialog message rendering

Render untrusted alert-dialog strings as plain text by default so user-controlled names and validation messages cannot inject GTK markup, while keeping an explicit trusted-markup API available for future use.

- [x] `tickets/11a-harden-alert-dialog-message-rendering.md`

### Milestone 12: Normalize reusable dialog button closing

Ensure every reusable dialog button closes its window after running any registered callback, and keep the window closing behavior intact even when a button has no callback attached.

- [x] `tickets/12a-normalize-reusable-dialog-button-closing.md`
