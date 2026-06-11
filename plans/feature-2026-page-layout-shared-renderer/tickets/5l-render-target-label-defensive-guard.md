# Ticket 5l: Render target label defensive guard

## Goal

Make the render-target label helper defend against invalid target arithmetic instead of relying on callers to avoid underflow.

## Scope

- Update `src/ui/workspace/page_layout/renderer/render_target.rs`.
- Change `page_render_target_display_label` so it returns `Result<String, PageRenderError>` instead of unconditionally returning `String`.
- Return the existing label strings for valid primary and continuation targets.
- Return a render-plan error when the supplied target would cause invalid arithmetic or does not match the derived page sequence.
- Keep the helper backend-neutral and aligned with the validation helper from ticket 5h.

## Checklist

- [ ] Change the label helper to return a result.
- [ ] Preserve the current labels for valid primary and continuation targets.
- [ ] Reject invalid targets before arithmetic underflow can occur.
- [ ] Add doc comments describing the defensive behavior.
- [ ] Add unit tests for valid and invalid target label generation.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_target.rs`
- Update or add these tests:
  - `page_render_target_display_label_generates_single_and_multi_letter_suffixes`
  - `page_render_target_display_label_rejects_invalid_target_arithmetic`
- Expected behavior:
  - valid targets continue to render the same labels as before
  - invalid targets return an error instead of underflowing or panicking

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_target -- --nocapture`

## Commit

- Commit after the ticket passes verification.
