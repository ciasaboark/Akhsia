# Ticket 10c: Legacy widget fallback bridge

## Goal

Replace the error-only legacy fallback stub in `src/ui/workspace/page_layout/renderer/widget_dispatch.rs` with a real fallback bridge so unmigrated widget kinds still render when the registry does not have an explicit shared renderer for them.

## Scope

- Update `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`.
- Replace `render_page_widget_legacy(...)` so it no longer returns an unconditional error for every widget kind.
- Add a real legacy dispatch path for the widget kinds that still need to render while the migration is in progress.
- Keep the registry-first behavior unchanged:
  - if `PageRenderableWidgetRegistryV1` has a renderer for the widget kind, use it
  - if the registry does not have a renderer, use the legacy fallback bridge instead
- Keep the fallback behavior explicit:
  - if a widget kind has no shared registry renderer and no legacy fallback implementation, return a clear error
  - do not silently drop the widget
- Preserve the existing `PageRenderError` type and error reporting style.
- Do not delete the registry-based path or rename the existing helper signatures unless the fallback bridge requires a small signature adjustment.

## Checklist

- [ ] Replace the error-only `render_page_widget_legacy(...)` stub with a real fallback implementation.
- [ ] Ensure `render_page_widget_with_legacy_fallback(...)` still prefers the shared registry when a renderer is registered.
- [ ] Add explicit legacy rendering coverage for the widget kinds that are still expected to work during migration.
- [ ] Keep the fallback path returning a clear error only when no legacy implementation exists for a kind.
- [ ] Add doc comments on any new helper types or functions.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`
- Add these tests:
  - `widget_dispatch_uses_the_legacy_fallback_for_unregistered_widgets`
  - `widget_dispatch_prefers_registered_renderers_over_legacy_fallback`
  - `widget_dispatch_returns_a_clear_error_when_no_legacy_renderer_exists`
- Expected behavior:
  - an unregistered widget kind renders successfully through the fallback bridge without a custom registry entry
  - a registered widget kind still uses the explicit registry renderer instead of the fallback bridge
  - a truly unsupported widget kind still returns a clear error instead of disappearing

## Verification

- `cargo test ui::workspace::page_layout::renderer::widget_dispatch -- --nocapture`

## Commit

- Commit after the ticket passes verification.
