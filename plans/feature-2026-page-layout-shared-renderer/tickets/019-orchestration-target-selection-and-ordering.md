# Ticket 019: Orchestration target selection and ordering

## Goal

Add the shared page renderer helpers that select the correct derived page slice and keep widget ordering deterministic for preview and PDF output.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/page_renderer.rs`.
- Add a helper named `resolve_page_render_target` that maps a `PageRenderTargetV1` to the matching derived `PageRenderPageV1`.
- Add a helper named `sorted_widgets_for_page_target` that returns the widgets for one page target in deterministic render order.
- Keep the sort order aligned with the existing page-layout render-plan rules: primary sort by `z_index`, then by stable object ID.
- Make the helpers backend-neutral and reusable by the entry point from ticket 018.

## Checklist

- [x] Add the page-target resolution helper.
- [x] Add the deterministic widget-order helper.
- [x] Keep the ordering aligned with the existing render-plan rules.
- [x] Add doc comments on the helpers.
- [x] Add unit tests for target resolution and ordering.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/page_renderer.rs`
- Add these tests:
  - `resolve_page_render_target_returns_the_matching_derived_page`
  - `sorted_widgets_for_page_target_orders_by_z_index_then_object_id`
  - `sorted_widgets_for_page_target_rejects_missing_targets`
- Expected behavior:
  - the helper returns the derived page that matches the requested page target
  - widgets are ordered by `z_index` and then by object ID for stable ties
  - invalid targets return an error before any widget rendering occurs

## Verification

- `cargo test ui::workspace::page_layout::renderer::page_renderer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
