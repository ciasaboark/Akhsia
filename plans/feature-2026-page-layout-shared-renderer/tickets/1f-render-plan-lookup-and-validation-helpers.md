# Ticket 006: Render-plan lookup and validation helpers

## Goal

Add the helpers that resolve which derived page belongs to a requested render target and reject invalid target combinations before rendering begins.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/render_target.rs` with helper functions named `page_render_targets_for_plan`, `page_render_page_for_target`, and `validate_page_render_target`.
- Add a helper that returns the matching derived page for a valid `PageRenderTargetV1`.
- Add a helper that returns the full set of valid page targets for a derived render plan.
- Add a helper that returns a `PageRenderError` when the requested page ID or continuation index does not exist.
- Make the helpers reusable by the shared page renderer and by any async thumbnail rendering path.

## Checklist

- [x] Add the plan lookup helper that resolves one valid page target to one derived page.
- [x] Add the plan enumeration helper that lists every valid page target in render order.
- [x] Add the validation helper that rejects invalid page IDs and continuation indexes.
- [x] Add doc comments on the helpers and errors.
- [x] Add unit tests for valid lookups, ordered enumeration, and rejection cases.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_target.rs`
- Add these tests:
  - `page_render_plan_lookup_returns_the_matching_page_for_a_valid_target`
  - `page_render_plan_enumeration_returns_all_valid_targets_in_render_order`
  - `page_render_plan_validation_rejects_missing_page_ids_and_out_of_range_continuations`
- Expected behavior:
  - a valid target resolves to the correct derived page
  - every valid target in the plan is returned exactly once and in render order
  - invalid page IDs and invalid continuation indexes return a render-plan error before any widget is asked to draw

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_target -- --nocapture`

## Commit

- Commit after the ticket passes verification.
