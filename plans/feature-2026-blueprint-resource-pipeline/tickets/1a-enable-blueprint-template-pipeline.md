# Ticket: Enable Blueprint template compilation in the build pipeline

Depends on: None

## Summary

Add the build/runtime plumbing needed for GTK Blueprint templates so this branch can compile Blueprint-backed widgets during the normal Cargo build.

This ticket should not convert any production UI sections yet. Its job is to make the project capable of compiling `.blp` templates and exposing them to composite-template widgets in a way that later component-conversion tickets can use.

## Current Behavior

The application currently builds only against hand-authored Rust widget trees. There is no Blueprint-enabled template path wired into the crate configuration, and there is no project-level convention for compiling `.blp` files as part of the normal build.

## Desired Behavior

After this ticket lands:

- the crate must enable the GTK Blueprint template path needed by `#[derive(gtk::CompositeTemplate)]`
- the build must be able to compile Blueprint templates that live in the repository
- the project must expose a stable way for later component tickets to reference Blueprint templates without inventing a new build system
- existing non-Blueprint widgets must continue to build unchanged

## Implementation Inventory

### Files to Change

- `Cargo.toml`
  1. Enable the GTK Blueprint template support needed by composite templates.
  2. Keep the existing Relm4 and GTK dependency versions aligned.
  3. Do not change unrelated dependency versions.

- `src/ui/mod.rs`
  1. Add a small module entry point for Blueprint-backed UI scaffolding if needed.
  2. Keep the existing UI module exports unchanged.
  3. Do not move existing widgets yet.

- `src/ui/blueprint_pipeline.rs`
  1. Add a tiny shared helper or marker module for Blueprint template loading/registration if the crate needs one.
  2. Keep the helper narrowly focused on template pipeline setup.
  3. Do not add user-facing behavior here.

### Types, Classes, and Functions

#### Create

- `blueprint_pipeline` module in `src/ui/blueprint_pipeline.rs`
  - Kind: module
  - Visibility/export: `pub(crate)` or module-private, depending on how the existing UI module is structured
  - Behavior:
    - provide the minimal shared setup needed for Blueprint-backed template widgets
    - keep the module small and dependency-free aside from GTK/Relm4 plumbing
  - Usage:
    - imported by later Blueprint-backed component modules

#### Update

- `Cargo.toml` GTK-related dependency section
  - Kind: dependency configuration
  - Required changes:
    1. Enable the Blueprint feature path required by composite templates.
    2. Keep the existing GTK/Relm4 versions compatible.
    3. Avoid adding unrelated dependencies.

### Tests

None. This ticket only enables the template pipeline and does not yet convert a production widget.

## Implementation Instructions

1. Update the Cargo dependency configuration so the GTK composite-template Blueprint path is available to the crate.
2. Add any small shared UI module needed to hold Blueprint pipeline setup code.
3. Do not convert user-facing widgets yet.
4. Do not add a packaging or release pipeline in this ticket; the goal is compile-time Blueprint support only.

## Acceptance Criteria

- [x] The crate can compile Blueprint-backed GTK composite templates.
- [x] Existing widgets still build and run unchanged.
- [x] No user-facing UI is converted yet.

## Out of Scope

- Do not convert existing application widgets to Blueprint.
- Do not redesign any UI.
- Do not add AppImage or installer packaging changes.
- Do not introduce new user-visible behavior.

# Verification

Run these checks after implementing this ticket:

1. Run the full build:
   `cargo build`
   - Expect the command to exit successfully.

2. Run the full test suite:
   `cargo test`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.

