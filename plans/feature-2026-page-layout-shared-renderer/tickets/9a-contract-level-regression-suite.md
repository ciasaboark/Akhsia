# Ticket 030: Contract-level regression suite

## Goal

Add the broad regression tests that prove the shared renderer foundation still behaves correctly across page targets, render context, slice context, render results, and orchestration helpers.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/tests.rs`.
- Add the module hook from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Build a single regression fixture that covers:
  - a primary page target
  - a continuation page target
  - a simple widget
  - an overflow-aware widget
  - a render result sequence
- Exercise the contract helpers from tickets 015 through 029 together.
- Keep the suite backend-neutral and focused on the shared seam.

## Checklist

- [x] Create the renderer regression-test module.
- [x] Add the module hook from `renderer/mod.rs`.
- [x] Add the shared regression fixture.
- [x] Add the contract-level regression tests.
- [x] Add doc comments on the test helpers where they are not obvious.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Add these tests:
  - `renderer_contract_regression_suite_keeps_primary_and_continuation_targets_stable`
  - `renderer_contract_regression_suite_keeps_context_slice_and_result_shapes_aligned`
  - `renderer_contract_regression_suite_keeps_orchestration_backend_neutral`
- Expected behavior:
  - primary and continuation targets continue to produce the expected labels and ordering
  - context, slice, and result shapes remain aligned across the shared contract
  - orchestration stays backend-neutral and does not require PDF or preview objects to exist

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
