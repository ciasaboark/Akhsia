# Ticket 009: Page-count invalidation and rerender refresh

## Goal

Recompute page counts and rerender the visible thumbnails whenever query changes or new query results can affect pagination.

## Scope

- Add the page-count invalidation helper that compares the current page-set inputs against the last rendered state.
- Rerun the helper when query add/remove/edit deltas change a page set's query bindings.
- Rerun the helper when new query results arrive for a page set's bound queries.
- If the page count changes, rerender the visible preview pages for that page set.
- Keep the helper aware that only the visible preview pages need thumbnails, not every page in the logical set.
- Make the helper return enough information for the browser to know whether to refresh labels, thumbnails, or both.
- Have the helper key off query UUIDs once milestone 2 has landed, but allow the current milestone 1 name-based flow to feed into the same refresh path for now.

## Types and helpers

- Add `PageSetRefreshReasonV1` with variants for:
  - `QueryDelta`
  - `QueryResultUpdate`
  - `ThumbnailRetry`
- Add `PageSetInvalidationInputV1` with at least:
  - `page_set_id: String`
  - `page_set_name: String`
  - `reason: PageSetRefreshReasonV1`
  - `affected_query_names: Vec<String>` or `affected_query_uuids: Vec<Uuid>` once milestone 2 is active
  - `current_page_count: usize`
- Add `PageSetInvalidationOutcomeV1` with flags for:
  - `page_count_changed`
  - `refresh_labels`
  - `rerender_visible_pages`
  - `cancel_stale_jobs`
- Add `PageSetViewerStateV1` fields for the last rendered page count, the current overlay labels, and the pending thumbnail job ID so the browser can apply the invalidation outcome deterministically.
- Add `fn compute_page_set_invalidation(page_set: &PageSetSummary, input: &PageSetInvalidationInputV1) -> PageSetInvalidationOutcomeV1`.
- Make the helper compare the current page count to the last rendered page count and only request visible-page rerenders when the count or visible-page output changed.
- Keep the helper pure so `viewer.rs` can decide how to act on the outcome and `layout_adapter.rs` can stay the page-count source of truth.
- Add a small browser-side application helper such as `fn apply_page_set_invalidation(page_set_state: &mut PageSetViewerStateV1, outcome: PageSetInvalidationOutcomeV1)` that updates labels, thumbnails, and job cancellation state from the helper result.

## Files likely involved

- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/ui/workspace/page_layout/renderer/viewer.rs`
- `src/ui/workspace/page_layout/renderer/viewer_state.rs`
- `src/ui/workspace/page_layout/renderer/render_target.rs`

## Checklist

- [ ] Add the invalidation helper.
- [ ] Wire query-delta changes into the invalidation path.
- [ ] Wire query-result refreshes into the invalidation path.
- [ ] Trigger rerender only when page count or visible-page output changes.
- [ ] Add doc comments on the helper and any support types.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - page counts are recomputed when relevant query IDs change
  - query-result updates trigger the helper
  - unchanged pagination does not rerender the visible thumbnails
  - visible-page rerenders stop at the browser preview window boundary

## Verification

- `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::viewer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
