# Ticket 017: Widget render contract integration tests

## Goal

Add the integration-style tests that prove the widget render contract and dispatch layer can render both simple widgets and overflow-aware widgets through the shared seam.

## Scope

- Create `src/ui/workspace/page_layout/renderer/tests.rs`.
- Add the module hook from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Add a dummy simple widget renderer and a dummy overflow-aware widget renderer in the test file.
- Add a recording draw sink in the test file.
- Exercise the registry-based dispatch path and the legacy fallback path from ticket 016.
- Keep the tests focused on the shared contract and dispatch layer only.

## Checklist

- [ ] Create the renderer integration-test module.
- [ ] Add the module hook from `renderer/mod.rs`.
- [ ] Add the dummy widget renderers and recording sink.
- [ ] Add the integration tests for the widget contract and dispatch layer.
- [ ] Add doc comments on the test helpers where they are not obvious.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Add these tests:
  - `widget_render_contract_integration_renders_a_simple_widget_through_the_registry`
  - `widget_render_contract_integration_renders_an_overflow_widget_with_slice_context`
  - `widget_render_contract_integration_uses_the_legacy_fallback_when_needed`
- Expected behavior:
  - a simple widget renderer receives the shared context and emits the expected abstract draw operations
  - an overflow-aware widget renderer receives the optional slice context and emits the expected abstract draw operations
  - the legacy fallback path remains usable for a widget kind that is not yet registered

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
