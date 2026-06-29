# Plan: June 2026 Code Audit

Branch: `feature/2026-june-code-audit`
Plan folder: `plans/feature-2026-june-code-audit/`

## Implementation Context

- Language: Unknown. Inspect `package.json` or project configuration to determine the primary language(s).
- Runtime: Unknown. Inspect `package.json` or project configuration.
- UI framework: Unknown. Inspect `src/` or project structure to determine framework.
- UI toolkit: Unknown. Inspect existing components to determine toolkit.
- Package manager: Unknown. Inspect `package.json`, `pnpm-lock.yaml`, `yarn.lock`, or `package-lock.json`.
- Test runner: Unknown. Inspect `package.json` scripts or project configuration.
- E2E test runner: Unknown. Inspect `package.json` or project configuration.
- Build command: Unknown. Inspect `package.json` scripts.
- Unit test command: Unknown. Inspect `package.json` scripts.
- Typecheck command: Unknown. Inspect `package.json` scripts or project configuration.
- Lint command: Unknown. Inspect `package.json` scripts or project configuration.
- Application entry point: Unknown. Inspect project structure.
- Main source directory: Unknown. Inspect project structure.
- Test file convention: Unknown. Inspect existing test files.

## Instructions for Implementing Agent

Implement this plan one ticket at a time.

1. Start with the first unchecked ticket listed under the first incomplete milestone.
2. Open and read only that ticket file.
3. Do not read ahead to later ticket files unless the current ticket explicitly names another ticket as a dependency.
4. Implement only the changes described in the current ticket.
5. Run the verification steps listed in the current ticket's `# Verification` section.
6. If every verification step passes, update this README by changing that ticket's checklist marker from `[ ]` to `[x]`.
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

If verification cannot be made to pass without going beyond the current ticket, stop work and notify the user. Include:

- The ticket file being implemented
- The verification command or manual check that failed
- The failure output or observed failure
- The files you believe would need changes
- Why those changes are outside the current ticket

## Milestones

### Milestone 1: Code smell audit and analysis

Run code quality tools and perform manual review to identify code smell and cleanup opportunities across the project. Results from this audit will drive all subsequent milestones.

- [x] `tickets/1a-audit-code-smell.md`
- [ ] `tickets/1b-cleanup-issues-from-audit.md`
- [ ] `tickets/1c-manual-code-review.md`
