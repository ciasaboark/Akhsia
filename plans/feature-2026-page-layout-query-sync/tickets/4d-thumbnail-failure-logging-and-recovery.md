# Ticket 015: Thumbnail failure logging and recovery

## Goal

Keep thumbnail failure handling lightweight while still leaving enough context to diagnose a broken page render and recover on the next invalidation.

## Scope

- Log only the minimal renderer-side context on thumbnail failure: query name, query UUID, page set name, and page number.
- Use a lightweight `log::warn!` or equivalent call from the renderer side; do not add new UI-visible error text.
- Keep UI behavior limited to the failure state already defined for milestone 3.
- Ensure a later invalidation can recover the thumbnail job after a failure.
- Do not add verbose logging or editor-facing error surfaces.

## Types and helpers

- Add `fn log_thumbnail_failure(query_name: &str, query_uuid: &Uuid, page_set_name: &str, page_number: usize)` or an equivalent private helper.
- Make the helper format one short warning line that includes only the requested context and no raw SQL, row data, or widget payloads.
- Keep the recovery path simple: the next call to `enqueue_thumbnail_job` for the same page set should replace the failed state.
- Use the same thumbnail state type from milestone 3 so the retry path can transition from failed -> loading -> ready without creating a new browser state model.

## Files likely involved

- `src/ui/workspace/page_layout/renderer/preview.rs`
- `src/ui/workspace/page_layout/renderer/viewer.rs`
- `src/ui/workspace/page_layout/renderer/viewer_state.rs`

## Checklist

- [ ] Add the lightweight failure log context.
- [ ] Preserve the existing failure tile behavior.
- [ ] Confirm failed thumbnails can be retried on the next invalidation.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify a failed thumbnail can be retried on a later invalidation.
- Add tests that verify the failure path preserves the lightweight fallback state.
  - Prefer a test that checks the log payload shape indirectly through the failure path rather than asserting on a full log capture.

## Verification

- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::viewer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
