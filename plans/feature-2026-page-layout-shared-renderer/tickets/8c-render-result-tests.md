# Ticket 029: Render result tests

## Goal

Add the integration-style tests that prove the shared render-result type preserves page metadata, draw operations, and full-plan aggregation order.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/tests.rs`.
- Add the module hook from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Add fixtures that cover:
  - one primary page result
  - one continuation page result
  - a multi-page aggregated result sequence
- Ensure at least one fixture includes more than one draw operation so the tests prove the recorded operations are preserved in order.
- Exercise the result helpers from tickets 027 and 028.
- Keep the tests focused on the shared result shape.

## Checklist

- [ ] Create the render-result integration-test module.
- [ ] Add the module hook from `renderer/mod.rs`.
- [ ] Add fixtures for primary pages, continuation pages, and multi-page aggregation.
- [ ] Add the render-result integration tests.
- [ ] Add doc comments on the test helpers where they are not obvious.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Add these tests:
  - `render_result_integration_represents_a_single_primary_page`
  - `render_result_integration_represents_a_single_continuation_page`
  - `render_result_integration_preserves_the_order_of_multiple_results`
- Expected behavior:
  - a single primary page result contains the correct metadata
  - a single continuation page result contains the correct metadata
  - each result preserves the recorded draw-operation order
  - multiple results are preserved in the same order they were produced

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
