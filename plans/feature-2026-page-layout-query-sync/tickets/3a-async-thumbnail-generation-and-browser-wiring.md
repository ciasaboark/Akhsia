# Ticket 008: Async thumbnail generation and browser wiring

## Goal

Replace the browser's placeholder page-set cards with async thumbnail rendering backed by the shared renderer, while keeping the existing loading animation visible until the render completes.

## Scope

- Wire the page-set browser cards to an async thumbnail generation path.
- Keep the pulsing background and spinning cursor visible while a thumbnail is still rendering.
- Swap in the rendered thumbnail when the async job completes.
- Leave the browser overlay labels as UI chrome only.
- Keep the rendering work separate from the page-content widgets themselves.
- Prefer a request API that returns a job ID or cancel handle so later invalidations can cancel stale work.
- Build the thumbnail by rendering the shared page target and then converting the shared render result into the browser widget, rather than reimplementing page drawing in the browser.

## Types and helpers

- Add `PageSetThumbnailJobV1` with at least:
  - `job_id: u64`
  - `page_set_index: usize`
  - `page_set_name: String`
  - `page_set_id: String`
  - `report_title: String`
- Add `PageSetThumbnailStateV1` with states for loading, ready, and failed.
- Add `fn enqueue_page_set_thumbnail_job(page_set: &PageSetSummary, report_title: &str) -> PageSetThumbnailJobV1` or a similarly shaped async request helper that returns the job ID/handle.
- Add `fn build_page_set_thumbnail_widget(result: &PageRenderResultV1) -> gtk::Widget` or reuse the existing preview adapter to convert the shared render result into the browser widget.
- Keep the queue/request helper isolated from GTK event wiring so it can be cancelled and retried deterministically.
- Store the pending job ID with the page-set card so stale completions can be ignored.
- Add a `pending_thumbnail_jobs_by_page_set: HashMap<String, u64>` field to `PageLayoutViewerStateV1` or the closest existing viewer state struct so the async request/response path has one source of truth for in-flight work.

## Files likely involved

- `src/ui/workspace/page_layout/editor/page_set_card.rs`
- `src/ui/workspace/page_layout/renderer/viewer.rs`
- `src/ui/workspace/page_layout/renderer/viewer_card.rs`
- `src/ui/workspace/page_layout/renderer/preview.rs`
- `src/ui/workspace/page_layout/renderer/mod.rs`

## Checklist

- [ ] Add the async thumbnail job entry point.
- [ ] Hook page-set cards to request thumbnails from that job.
- [ ] Preserve the loading state until render completion.
- [ ] Swap the card content to the rendered thumbnail when ready.
- [ ] Add doc comments on the new thumbnail helpers.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - a card starts in the loading state
  - a successful async render replaces the placeholder with a thumbnail
  - browser overlay labels remain separate from rendered page content
  - stale work can be superseded without flashing the completed state

## Verification

- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::viewer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
