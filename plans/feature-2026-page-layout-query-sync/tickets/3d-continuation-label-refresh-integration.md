# Ticket 011: Continuation label refresh integration

## Goal

Refresh the browser's overlay page labels from the shared renderer/page-target helpers whenever page counts change.

## Scope

- Keep the browser overlay labels separate from rendered page content.
- Use the shared renderer/page-target label helpers as the source of truth for displayed labels.
- Refresh the visible labels after page-count changes or thumbnail rerenders.
- Do not move page-number drawing into the rendered page content in this milestone.

## Types and helpers

- Add `PageSetLabelRefreshStateV1` or a similarly small browser state helper that stores the last labels shown for each visible card.
- Add `fn refresh_page_set_overlay_labels(page_set: &PageSetSummary, visible_page_targets: &[PageRenderTargetV1]) -> Vec<String>`.
- Make the browser call `page_render_target_display_label` for each visible page target instead of duplicating label rules.
- Keep the overlay labels as a browser-only data structure so the rendered page image stays untouched.
- Make the label refresh helper return the new labels in display order so the view layer can replace only the labels that changed.

## Files likely involved

- `src/ui/workspace/page_layout/renderer/viewer.rs`
- `src/ui/workspace/page_layout/renderer/viewer_card.rs`
- `src/ui/workspace/page_layout/renderer/render_target.rs`
- `src/ui/workspace/page_layout/renderer/viewer_state.rs`

## Checklist

- [ ] Add the label refresh integration path.
- [ ] Hook it into the page-count invalidation result.
- [ ] Keep the overlay labels UI-only.
- [ ] Add doc comments on the new helper(s).
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - overlay labels refresh when page counts change
  - the label helpers remain the source of truth
  - the browser does not draw page numbers into the rendered page content
  - continuation labels stay stable across thumbnail refreshes for the same page targets

## Verification

- `cargo test ui::workspace::page_layout::renderer::viewer_state -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::render_target -- --nocapture`

## Commit

- Commit after the ticket passes verification.
