# Ticket 023: Adapter boundary tests

## Goal

Add the integration-style tests that prove the PDF and preview adapters both consume the same shared render result and its recorded draw operations without re-deciding layout.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/tests.rs`.
- Add the module hook from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Add shared render-result fixtures and a dummy draw sink or recording helper that can be reused by both adapters.
- Exercise the PDF and preview adapter entry points from tickets 021 and 022.
- Verify that adapter failures are distinct from shared render-plan validation failures.
- Verify that the same recorded draw operations are passed to both adapters in the same order.

## Checklist

- [ ] Create the renderer adapter integration-test module.
- [ ] Add the module hook from `renderer/mod.rs`.
- [ ] Add the shared render-result fixtures and recording helpers.
- [ ] Add the adapter boundary integration tests.
- [ ] Add doc comments on the test helpers where they are not obvious.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Add these tests:
  - `adapter_boundary_integration_shares_the_same_render_result_for_pdf_and_preview`
  - `adapter_boundary_integration_isolates_backend_emission_failures_from_validation_failures`
  - `adapter_boundary_integration_supports_single_page_thumbnail_jobs`
- Expected behavior:
  - the PDF and preview adapters consume the same shared render result
  - backend conversion failures stay isolated from shared target validation
  - single-page adapter rendering works for thumbnail jobs

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
