# Ticket 010: Thumbnail failure fallback

## Goal

Show a clear error state when async thumbnail generation fails instead of leaving the card in a loading state.

## Scope

- Stop the loading animation when thumbnail generation fails.
- Remove the spinner from the page-set card.
- Show a centered black error icon on a white page tile.
- Keep the failed tile stable so it reads as a completed error state, not an active loading state.
- Keep the fallback local to the browser thumbnail UI.

## Types and helpers

- Extend `PageSetThumbnailStateV1` with a failed state that can store the job ID, page-set name, and the minimal failure context.
- Add `fn build_page_set_thumbnail_failure_widget(page_set_name: &str) -> gtk::Widget` or an equivalent helper that creates the white tile with a centered black error icon.
- Add `fn mark_page_set_thumbnail_failed(page_set_id: &str, job_id: u64, error: &str)` or an equivalent state transition helper that swaps the card out of loading mode.
- Make the failure state reusable so a later invalidation can replace it with a new loading job.

## Files likely involved

- `src/ui/workspace/page_layout/renderer/viewer_card.rs`
- `src/ui/workspace/page_layout/renderer/viewer.rs`
- `src/ui/workspace/page_layout/editor/page_set_card.rs`

## Checklist

- [ ] Add the thumbnail failure fallback state.
- [ ] Replace the loading animation with the error tile on failure.
- [ ] Add doc comments on the new failure-state helpers.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - thumbnail failure exits the loading state
  - the error icon is shown instead of the spinner
  - the fallback tile stays visually stable after failure
  - a later successful retry can replace the error tile

## Verification

- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`

## Commit

- Commit after the ticket passes verification.
