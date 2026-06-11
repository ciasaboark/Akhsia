# Ticket 025: Render-plan object and label lookups

## Goal

Add the helpers that return the derived page for a valid target and the user-facing label for that target.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/render_plan.rs`.
- Add a helper named `page_render_page_for_target` that returns the matching derived `&PageRenderPageV1` for one valid `PageRenderTargetV1`.
- Add a helper named `page_render_target_label` that returns the display label for one valid target as a `String`.
- Make the helpers reuse the target-validation logic from ticket 024 and the canonical label formatting helper from `render_target.rs`.
- Keep the lookup results backend-neutral and derived from the render plan, not from raw persisted objects.
- Do not delete or rename the existing lookup or label helpers while making this change. If a helper already exists with the right name, update it in place instead of introducing a second competing implementation.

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
  - `page_render_page_for_target_returns_the_matching_derived_page`
  - `page_render_target_label_matches_the_display_label_for_primary_and_continuation_pages`
  - `page_render_page_for_target_rejects_invalid_targets`
- Expected behavior:
  - the helper returns the derived page for the requested target
  - the label helper returns `1`, `1A`, `1B`, and so on as appropriate, using the same continuation-label rules as `page_render_target_display_label`
  - invalid targets return an error before any widget rendering occurs

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_plan -- --nocapture`

## Commit

- Commit after the ticket passes verification.
