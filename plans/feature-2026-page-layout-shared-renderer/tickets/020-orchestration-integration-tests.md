# Ticket 020: Orchestration integration tests

## Goal

Add the integration-style tests that prove the page renderer coordinates the correct widgets, in the correct order, for a requested page target.

## Scope

- Create `src/ui/workspace/page_layout/renderer/tests.rs`.
- Add the module hook from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Add fixtures with:
  - multiple widgets with different `z_index` values
  - at least one overflow-aware widget
  - at least one invalid target case
- Exercise the page renderer entry point from ticket 018.
- Verify the renderer can render one page target without requiring a full-document emit step.

## Checklist

- [ ] Create the renderer integration-test module.
- [ ] Add the module hook from `renderer/mod.rs`.
- [ ] Add the fixtures for ordering, overflow, and invalid-target behavior.
- [ ] Add the orchestration integration tests.
- [ ] Add doc comments on the test helpers where they are not obvious.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Add these tests:
  - `orchestration_integration_renders_the_requested_page_target`
  - `orchestration_integration_preserves_widget_ordering_for_tied_z_indexes`
  - `orchestration_integration_rejects_invalid_targets_before_page_rendering`
- Expected behavior:
  - the renderer draws only the widgets that belong to the requested page target
  - the renderer uses deterministic ordering for widgets with tied `z_index` values
  - invalid targets fail before any draw operations are recorded

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
