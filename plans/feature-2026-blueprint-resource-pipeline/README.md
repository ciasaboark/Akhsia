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
- [ ] `tickets/1b-blueprint-template-smoke-test.md`

