# Ticket 024: Render target lookup and continuation validation

## Goal

Add the helpers that confirm a requested render target exists, resolve its continuation count, and reject any target whose page ID, page index, or continuation index does not match the derived render plan before any rendering work starts.

## Scope

- Create or extend `src/ui/workspace/page_layout/renderer/render_target.rs`.
- Add a helper named `page_render_target_exists` that returns whether a `PageRenderTargetV1` matches one derived `PageRenderPageV1` in a `PageRenderPlanV1`.
- Add a helper named `page_render_continuation_count` that returns how many derived pages share the same `page_id` as the requested target.
- Add a helper named `validate_page_render_target` that returns `PageRenderError` for missing pages, mismatched page indexes, or out-of-range continuation indexes.
- Keep the lookup logic backend-neutral and reusable by orchestration and adapter code.

## Checklist

- [ ] Add the render-target existence helper.
- [ ] Add the continuation-count helper.
- [ ] Add the validation helper.
- [ ] Add doc comments on the helpers and error paths.
- [ ] Add unit tests for valid and invalid target validation.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_target.rs`
- Add these tests:
  - `page_render_target_exists_returns_true_for_valid_targets`
  - `page_render_target_exists_returns_false_for_missing_pages_and_invalid_continuations`
  - `validate_page_render_target_rejects_out_of_range_continuations`
- Expected behavior:
  - a valid target matches exactly one derived page in the plan
  - missing page IDs, mismatched page indexes, and invalid continuation indexes return `false` or an error
  - validation fails before any later render work begins

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_target -- --nocapture`

## Commit

- Commit after the ticket passes verification.
