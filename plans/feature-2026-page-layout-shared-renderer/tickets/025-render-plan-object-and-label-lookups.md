# Ticket 025: Render-plan object and label lookups

## Goal

Add the helpers that return the derived page objects for a valid target and the user-facing label for that target.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/render_plan.rs`.
- Add a helper named `page_render_objects_for_target` that returns the derived widgets or page objects for one valid `PageRenderTargetV1`.
- Add a helper named `page_render_target_label` that returns the display label for one valid target.
- Make the helpers reuse the target-validation logic from ticket 024.
- Keep the lookup results backend-neutral and derived from the render plan, not from raw persisted objects.

## Checklist

- [ ] Add the page-object lookup helper.
- [ ] Add the page-label lookup helper.
- [ ] Reuse the target-validation helpers from ticket 024.
- [ ] Add doc comments on the helpers.
- [ ] Add unit tests for object lookup and label lookup.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_plan.rs`
- Add these tests:
  - `page_render_objects_for_target_returns_the_matching_derived_widgets`
  - `page_render_target_label_matches_the_display_label_for_primary_and_continuation_pages`
  - `page_render_objects_for_target_rejects_invalid_targets`
- Expected behavior:
  - the helper returns the widgets for the requested derived page
  - the label helper returns `1`, `1A`, `1B`, and so on as appropriate
  - invalid targets return an error before any widget rendering occurs

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_plan -- --nocapture`

## Commit

- Commit after the ticket passes verification.
