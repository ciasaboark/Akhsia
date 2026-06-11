# Ticket 5h: Render target validation and label hardening

## Goal

Make render-target validation and continuation-label generation agree on the exact target identity rules and handle long continuation sequences without truncation.

## Scope

- Update `src/ui/workspace/page_layout/renderer/render_target.rs`.
- Make `page_render_page_for_target` and `validate_page_render_target` use the same exact target-matching rules for `page_id`, `page_index`, and `continuation_index`.
- Keep the validation helper aligned with the derived page sequence in the render plan.
- Update `page_render_target_display_label` so continuation suffixes remain stable for long continuation sequences by using multi-letter labels after `Z` instead of failing or truncating.
- Keep the target-label logic backend-neutral and derived from the render plan.

## Checklist

- [ ] Align the target lookup and validation rules.
- [ ] Preserve the current primary-page label behavior.
- [ ] Extend continuation labels beyond `Z` in a stable way.
- [ ] Add doc comments on the label and validation helpers.
- [ ] Add unit tests for label generation and target validation.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_target.rs`
- Add these tests:
  - `page_render_target_display_label_generates_single_and_multi_letter_suffixes`
  - `validate_page_render_target_rejects_missing_pages_page_indexes_and_continuation_indexes`
  - `page_render_page_for_target_matches_the_same_target_checks_as_validation`
- Expected behavior:
  - primary targets keep their existing numeric labels
  - continuation labels advance past `Z` using stable multi-letter suffixes
  - page lookup and validation reject missing page IDs, mismatched page indexes, and invalid continuation indexes consistently

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_target -- --nocapture`

## Commit

- Commit after the ticket passes verification.
