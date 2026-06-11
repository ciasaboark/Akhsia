# Ticket 026: Lookup helper tests

## Goal

Add the integration-style tests that prove the render-target lookup helpers, derived-page lookup helpers, and continuation discovery helpers all agree on the same valid targets.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/tests.rs`.
- Add the module hook from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Add fixtures that include:
  - a primary page
  - a continuation page
  - an invalid continuation request
- Include at least one target whose continuation label is not the primary page label, so the tests prove the helper path works for both primary and continuation targets.
- Exercise the helpers from tickets 024 and 025 together.
- Keep the tests focused on lookup and validation, not backend emission.

## Checklist

- [ ] Create the lookup-helper integration-test module.
- [ ] Add the module hook from `renderer/mod.rs`.
- [ ] Add fixtures for primary, continuation, and invalid targets.
- [ ] Add the lookup-helper integration tests.
- [ ] Add doc comments on the test helpers where they are not obvious.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Add these tests:
  - `lookup_helper_integration_returns_matching_widgets_and_labels_for_primary_targets`
  - `lookup_helper_integration_returns_matching_widgets_and_labels_for_continuation_targets`
  - `lookup_helper_integration_rejects_invalid_continuation_requests`
- Expected behavior:
  - primary targets resolve to the correct widgets and label
  - continuation targets resolve to the correct widgets and label
  - invalid requests fail before rendering or backend conversion starts

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
