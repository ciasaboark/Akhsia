# Ticket 001: Page render target identity and labels

## Goal

Define the concrete page target that the shared renderer uses to identify one renderable page slice and turn that target into the user-facing page label.

## Scope

- Add `PageRenderTargetV1` in `src/ui/workspace/page_layout/renderer/render_target.rs`.
- Carry the logical page number, the continuation index, and the stable page definition ID the target belongs to.
- Add a helper named `page_render_target_display_label` that derives display labels like `1`, `1A`, and `1B` from the target plus a flag that says whether the page has continuation slices.
- Add helper methods named `is_primary` and `is_continuation` that tell callers whether the target is the primary slice or a continuation slice.
- Export the new module from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Leave the existing page derivation and widget rendering logic untouched.

## Checklist

- [ ] Add the new page target type.
- [ ] Add the label helper and the primary/continuation helper methods.
- [ ] Export the new module from `renderer/mod.rs`.
- [ ] Add doc comments on the new type and helpers.
- [ ] Add unit tests for target identity and label derivation.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_target.rs`
- Add these tests:
  - `page_render_target_display_label_uses_plain_number_when_no_continuations_exist`
  - `page_render_target_display_label_uses_letter_suffixes_when_continuations_exist`
  - `page_render_target_is_primary_only_when_continuation_index_is_zero`
  - `page_render_target_is_continuation_only_when_continuation_index_is_nonzero`
- Expected behavior:
  - a target for a page with no continuation slices renders as the plain page number, such as `1`
  - a target for a page with continuation slices renders as `1A`, `1B`, and so on
  - `is_primary()` returns `true` only for continuation index `0`
  - `is_continuation()` returns `true` only for continuation indexes greater than `0`

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_target -- --nocapture`

## Commit

- Commit after the ticket passes verification.
