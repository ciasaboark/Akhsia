# Ticket: Correct the Blueprint smoke test to use GTK composite templates

Depends on: `tickets/1b-blueprint-template-smoke-test.md`

## Summary

The current smoke test does not exercise the intended Blueprint-backed widget path. It uses Relm4's `widget_template` macro and a hand-built widget tree, so the `.blp` file is not actually the source of the widget layout.

Replace that implementation with the real GTK composite-template path so the smoke test proves that a `.blp` file is compiled and bound to a GTK widget class. The test must also stop manually initializing GTK so it does not interfere with later GTK unit tests in the same binary.

## Current Behavior

`src/ui/blueprint_smoke_test/mod.rs` currently defines the smoke widget with `#[relm4::widget_template]` and inline `view!` markup. The companion `smoke_widget.blp` file exists, but the Rust code does not reference it, so the `.blp` file is effectively dead.

The smoke test also uses a manual `gtk::init()` fallback path. That is not appropriate for this plan because this crate already uses GTK test helpers elsewhere, and a manual init path can poison later GTK tests by initializing GTK on the wrong thread.

## Desired Behavior

After this ticket lands:

- `BlueprintSmokeTestWidget` is implemented as a GTK `CompositeTemplate` widget class
- `src/ui/blueprint_smoke_test/smoke_widget.blp` is the template source used by the widget
- the `.blp` file is valid Blueprint DSL syntax, not XML template markup
- the template class name and template-child ids match the Rust widget definition exactly
- the smoke test uses `#[gtk::test]`
- the smoke test instantiates the widget without calling `gtk::init()` manually
- the test asserts that at least one template child exists and has the expected value
- the smoke test continues to stay out of the production UI shell

## Implementation Inventory

### Files to Change

- `src/ui/blueprint_smoke_test/mod.rs`
  1. Replace the `#[relm4::widget_template]` implementation with a GTK subclass that derives `gtk::CompositeTemplate`.
  2. Point the widget at `src/ui/blueprint_smoke_test/smoke_widget.blp` with `#[template(file = "...")]` and bind one `gtk::TemplateChild<gtk::Label>` named `smoke_label`.
  3. Update the unit test to use `#[gtk::test]`, instantiate the widget through `glib::Object::new()`, and assert on the template child text.

- `src/ui/blueprint_smoke_test/smoke_widget.blp`
  1. Rewrite the template as valid Blueprint DSL.
  2. Use a `Box` parent with one `Label` child named `smoke_label`.
  3. Keep the template minimal and self-contained.

### Types, Classes, and Functions

#### Create

- `imp::BlueprintSmokeTestWidget` in `src/ui/blueprint_smoke_test/mod.rs`
  - Kind: GTK subclass backing type
  - Signature: `#[derive(Debug, Default, gtk::CompositeTemplate)]` on the private implementation struct
  - Visibility/export: private
  - Inputs: the Blueprint template file referenced by `#[template(file = "...")]`
  - Output/return value: a GTK widget class that can be wrapped and instantiated as a normal widget
  - Behavior:
    - binds the Blueprint template in `class_init`
    - initializes the template in `instance_init`
    - exposes a template child named `smoke_label`
  - Errors/exceptions:
    - must not panic when the template is valid
  - Usage:
    - used only by the smoke test in the same module

#### Update

- `BlueprintSmokeTestWidget` in `src/ui/blueprint_smoke_test/mod.rs`
  - Kind: public wrapper type
  - Current signature: Relm4 widget-template wrapper
  - New signature: GTK wrapper around `imp::BlueprintSmokeTestWidget`
  - Required changes:
    1. Replace the Relm4 `widget_template` macro usage entirely.
    2. Keep the widget root as a `gtk::Box`.
    3. Expose the template child through the GTK subclass implementation.
  - Behavior to preserve:
    - the widget stays test-only and remains outside the production shell

- `blueprint_smoke_widget_can_be_instantiated` in `src/ui/blueprint_smoke_test/mod.rs`
  - Kind: unit test
  - Current signature: plain `#[test]` function with manual GTK init
  - New signature: `#[gtk::test] fn blueprint_smoke_widget_can_be_instantiated()`
  - Required changes:
    1. Remove the `gtk::is_initialized()` / `gtk::init()` branch.
    2. Instantiate the widget with `glib::Object::new()`.
    3. Assert that `widget.imp().smoke_label.label()` returns `Blueprint smoke test`.
  - Behavior to preserve:
    - the test still proves the widget can be instantiated and its template child is bound

### Tests

#### Update

- Test file: `src/ui/blueprint_smoke_test/mod.rs`
  - Existing test name: `blueprint_smoke_widget_can_be_instantiated`
  - New test name: `blueprint_smoke_widget_can_be_instantiated`
  - Test type: unit
  - Required changes:
    1. Convert the test to `#[gtk::test]`.
    2. Remove all manual `gtk::init()` calls and initialization branching.
    3. Add an assertion against the bound template child from the GTK composite template.
  - Expect:
    - the test passes without manual GTK initialization
    - the widget is constructed from the `.blp` template
  - Existing behavior to preserve:
    - the smoke widget remains isolated from the main application UI

## Implementation Instructions

1. Rewrite the smoke widget as a GTK composite-template widget class instead of a Relm4 widget-template example.
2. Make `smoke_widget.blp` a valid Blueprint DSL file whose class and child ids match the Rust widget exactly.
3. Remove the manual GTK init fallback from the smoke test and run it through `#[gtk::test]`.
4. Keep the widget tiny: one root `gtk::Box`, one `gtk::Label` child, and one assertion on the child text is enough.
5. Do not add the smoke widget to the visible app shell or any production component tree.

## Acceptance Criteria

- [ ] The smoke widget loads its layout from `src/ui/blueprint_smoke_test/smoke_widget.blp`.
- [ ] The smoke test uses `#[gtk::test]` and does not call `gtk::init()` manually.
- [ ] The smoke test can instantiate the widget and read back the bound `smoke_label` child text.
- [ ] Running the full test suite serially does not fail because of the smoke test's GTK initialization path.

## Out of Scope

- Do not convert any production UI widget to Blueprint yet.
- Do not add a build.rs packaging pipeline.
- Do not add runtime resource loading beyond what is required for the smoke test.
- Do not change unrelated GTK tests.
- Do not redesign the smoke widget beyond the minimal template required to prove the pipeline.

# Verification

Run these checks after implementing this ticket:

1. Run the smoke-test module on its own:
   `cargo test ui::blueprint_smoke_test -- --nocapture --test-threads=1`
   - Expect the command to exit successfully.

2. Run the full test suite serially:
   `cargo test -- --test-threads=1`
   - Expect the command to exit successfully.

3. Run the build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
