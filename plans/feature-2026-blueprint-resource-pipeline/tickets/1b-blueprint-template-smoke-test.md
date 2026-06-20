# Ticket: Add a Blueprint template smoke test

Depends on: `tickets/1a-enable-blueprint-template-pipeline.md`

## Summary

Add one minimal Blueprint-backed widget or test-only component that proves the Blueprint template pipeline actually works end to end.

This ticket should create the smallest possible smoke test for the new pipeline. It must prove that a Blueprint template compiles, the widget class can be instantiated, and the component behaves like a normal GTK widget. It should not convert any real application UI yet.

## Current Behavior

After the pipeline ticket, the project should be able to compile Blueprint templates, but there is still no concrete widget in the repository that exercises the new path.

## Desired Behavior

After this ticket lands:

- at least one Blueprint template in the repository is compiled by the build
- a minimal Blueprint-backed widget or test-only component can be instantiated in a unit test
- the test should prove the template children are bound and the widget can be created without runtime template-loading errors
- the smoke test should not affect the visible production UI

## Implementation Inventory

### Files to Change

- `src/ui/blueprint_smoke_test/mod.rs`
  1. Add a minimal composite-template widget or test-only component that uses a Blueprint template.
  2. Keep the widget intentionally small and self-contained.
  3. Do not hook it into the main application flow.

- `src/ui/blueprint_smoke_test/smoke_widget.blp`
  1. Add a minimal Blueprint template for the smoke-test widget.
  2. Keep the template to a simple container and one or two bound children.
  3. Do not copy any production UI layout into this file.

- `src/ui/mod.rs`
  1. Export the smoke-test module only if needed for unit tests.
  2. Keep the production UI module structure unchanged otherwise.
  3. Do not wire the widget into the app shell.

### Types, Classes, and Functions

#### Create

- `BlueprintSmokeTestWidget` in `src/ui/blueprint_smoke_test/mod.rs`
  - Kind: component/widget class
  - Signature: a minimal GTK composite-template widget class compatible with the existing gtk4/Relm4 setup
  - Visibility/export: module-private unless the tests require otherwise
  - Behavior:
    - loads the template defined in `smoke_widget.blp`
    - exposes one template child that the test can inspect
    - can be instantiated without launching the full application
  - Errors/exceptions:
    - must not panic during normal instantiation when the template is valid
  - Usage:
    - used by the smoke test in the same module

### Tests

#### Create

- Test file: `src/ui/blueprint_smoke_test/mod.rs`
  - Test name: `blueprint_smoke_widget_can_be_instantiated`
  - Test type: unit
  - Setup:
    - initialize GTK using the same test style already used elsewhere in the crate
    - ensure the Blueprint template is available to the test binary
  - Action:
    - instantiate the widget
    - access at least one template child
  - Expect:
    - the widget constructs successfully
    - the template child exists and has the expected basic properties
  - Mocks/fixtures:
    - None
  - Existing behavior to preserve:
    - the rest of the UI module tree remains unchanged

## Implementation Instructions

1. Add the smallest possible Blueprint-backed widget that exercises the new template pipeline.
2. Add a simple `.blp` file for that widget.
3. Add a unit test that instantiates the widget and confirms its template child bindings are present.
4. Keep the smoke test isolated from the production app shell and unrelated widgets.

## Acceptance Criteria

- [x] The smoke-test widget is compiled from a Blueprint template.
- [x] The smoke-test widget can be instantiated in a unit test.
- [x] The smoke test does not change the visible application UI.

## Out of Scope

- Do not convert production dialogs or panels yet.
- Do not redesign any existing application UI.
- Do not add packaging changes.
- Do not add runtime template loading beyond what is needed for the smoke test.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted smoke-test module:
   `cargo test ui::blueprint_smoke_test -- --nocapture`
   - Expect the command to exit successfully.

2. Run the full build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.

