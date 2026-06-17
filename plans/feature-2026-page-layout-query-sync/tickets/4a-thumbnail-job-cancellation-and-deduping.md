# Ticket 012: Thumbnail job cancellation and deduping

## Goal

Prevent stale thumbnail jobs from wasting work when a newer page-set invalidation supersedes them.

## Scope

- Add an explicit job identifier or cancel handle to the page-preview thumbnail request path.
- Prefer a `u64` job ID or equivalent stable handle that the queue can later cancel.
- Expose a simple request/cancel API such as `enqueue_thumbnail_job(...) -> job_id` and `cancel_thumbnail_job(job_id)`.
- Track the pending thumbnail job for each page set in the preview/browser state.
- Cancel or supersede stale jobs when a newer invalidation arrives for the same page set.
- Keep the behavior internal to the thumbnail pipeline and do not add editor UI changes.

## Types and helpers

- Add `PageSetThumbnailQueueV1` with at least:
  - `next_job_id: u64`
  - `pending_job_ids_by_page_set: HashMap<String, u64>`
- Add `fn enqueue_thumbnail_job(queue: &mut PageSetThumbnailQueueV1, request: PageSetThumbnailJobV1) -> u64`.
- Add `fn cancel_thumbnail_job(queue: &mut PageSetThumbnailQueueV1, job_id: u64) -> bool`.
- Add `fn supersede_thumbnail_job(queue: &mut PageSetThumbnailQueueV1, page_set_id: &str, request: PageSetThumbnailJobV1) -> u64`.
- Make the queue reject stale completions by checking the stored job ID before writing the result back into browser state.
- Keep the queue state in `viewer_state.rs` so the browser shell can own it without coupling the preview code to GTK callbacks.

## Files likely involved

- `src/ui/workspace/page_layout/renderer/viewer.rs`
- `src/ui/workspace/page_layout/renderer/viewer_state.rs`
- `src/ui/workspace/page_layout/renderer/preview.rs`
- `src/ui/workspace/page_layout/editor/page_set_card.rs`

## Checklist

- [ ] Add the thumbnail job identity or cancel handle.
- [ ] Track pending jobs by page set.
- [ ] Cancel or supersede stale jobs when a newer request arrives.
- [ ] Add doc comments on the new job-tracking helpers.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - stale thumbnail work is cancelled or ignored
  - the latest invalidation wins for one page set
  - unrelated page sets do not cancel each other
  - a cancelled thumbnail request does not overwrite a newer completed thumbnail

## Verification

- `cargo test ui::workspace::page_layout::renderer::viewer -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`

## Commit

- Commit after the ticket passes verification.
