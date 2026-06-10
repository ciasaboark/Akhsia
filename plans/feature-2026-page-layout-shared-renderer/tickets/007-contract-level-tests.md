# Ticket 007: Contract-level tests

## Goal

Add the integration-style tests that prove the shared renderer contract types work together before any real preview or PDF backend starts using them.

## Scope

- Create `src/ui/workspace/page_layout/renderer/tests.rs`.
- Add a `#[cfg(test)] mod tests;` hook in `src/ui/workspace/page_layout/renderer/mod.rs` so the new test file is compiled and run.
- Add a dummy widget registry, dummy widget renderer, and recording sink inside the test file.
- Exercise the page target, render context, slice context, lookup helpers, and orchestration API together.
- Keep the tests focused on the shared contract only; do not wire them into the preview or PDF backend modules yet.

## Checklist

- [ ] Create the renderer contract test module.
- [ ] Add the module hook from `renderer/mod.rs`.
- [ ] Add the dummy registry, dummy widget renderer, and recording sink used by the integration tests.
- [ ] Add the contract-level integration tests.
- [ ] Add doc comments on the test helpers where they are not obvious.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Add these tests:
  - `shared_renderer_contract_rejects_invalid_targets_before_widget_rendering`
  - `shared_renderer_contract_builds_page_and_slice_contexts_for_one_target`
  - `shared_renderer_contract_routes_widgets_through_the_registry_and_recording_sink`
- Expected behavior:
  - invalid page targets fail before the dummy widget renderer is called
  - a valid target produces the correct page context and slice context for the current page and widget slice
  - the orchestration layer routes widgets through the registry and the recording sink captures the expected abstract draw calls

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
