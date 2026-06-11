# Ticket 5i: Legacy widget fallback implementation

## Goal

Implement the actual legacy rendering path for widgets that have not yet been migrated to the shared widget registry, so the fallback bridge renders output instead of failing every unregistered widget.

## Scope

- Update `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`.
- Replace the stubbed `render_page_widget_legacy` implementation with real legacy rendering for the widget kinds that already exist in the old renderer path.
- Keep `render_page_widget_with_legacy_fallback` returning `Result<(), PageRenderError>`.
- Make unregistered widget kinds render through the legacy path instead of returning an error when a legacy renderer exists.
- Keep registered widget kinds on the shared registry path.
- Keep the legacy fallback backend-neutral at the dispatch layer, but allow it to delegate to the existing backend-specific legacy widget helpers where necessary.

## Checklist

- [ ] Add legacy rendering for the widget kinds that are still unmigrated.
- [ ] Route unregistered widget kinds through the real legacy path.
- [ ] Preserve the shared registry path for already-migrated widget kinds.
- [ ] Return an error only when neither the registry nor the legacy path can render the widget kind.
- [ ] Add doc comments on the legacy helper and fallback bridge.
- [ ] Add unit tests that prove an unmigrated widget renders through the fallback path.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`
- Add these tests:
  - `widget_dispatch_uses_the_legacy_fallback_for_unregistered_widgets`
  - `widget_dispatch_renders_unmigrated_widgets_through_the_legacy_path`
  - `widget_dispatch_returns_an_error_only_when_no_registry_or_legacy_renderer_exists`
- Expected behavior:
  - an unmigrated widget kind is rendered by the legacy helper
  - the legacy path emits draw operations instead of returning an error for supported unmigrated kinds
  - a widget kind with no registry entry and no legacy implementation still returns an error

## Verification

- `cargo test ui::workspace::page_layout::renderer::widget_dispatch -- --nocapture`

## Commit

- Commit after the ticket passes verification.
