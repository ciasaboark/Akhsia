# Ticket 5d: Legacy widget dispatch fallback

## Goal

Make the widget dispatch fallback actually render unmigrated widgets instead of silently dropping them.

## Scope

- Update `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`.
- Add a private helper named `render_page_widget_legacy` that contains the legacy fallback path for widget kinds that have not yet been registered in the shared widget registry.
- Change `render_page_widget_with_legacy_fallback` so it returns `Result<(), PageRenderError>` instead of silently returning `()`.
- Keep registered widget kinds on the shared registry path.
- Send unregistered widget kinds through the explicit legacy helper instead of skipping them.
- Return a clear render error if neither the registry path nor the legacy path can render the widget kind.
- Keep the fallback backend-neutral and limited to the dispatch layer.

## Checklist

- [ ] Add the legacy widget fallback helper.
- [ ] Change the fallback entry point to return a result.
- [ ] Route unregistered widget kinds through the legacy helper.
- [ ] Keep registered widget kinds on the shared registry path.
- [ ] Return a clear error instead of silently skipping unsupported kinds.
- [ ] Add doc comments on the helper and fallback entry point.
- [ ] Add unit tests for registered, fallback, and unsupported widget kinds.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`
- Add these tests:
  - `widget_dispatch_uses_the_registered_renderer_when_available`
  - `widget_dispatch_uses_the_legacy_fallback_for_unregistered_widgets`
  - `widget_dispatch_returns_an_error_when_no_legacy_renderer_exists`
- Expected behavior:
  - a registered widget kind is rendered by the shared registry path
  - an unregistered widget kind is rendered by the explicit legacy fallback path
  - a widget kind with no registry entry and no legacy implementation returns an error instead of disappearing

## Verification

- `cargo test ui::workspace::page_layout::renderer::widget_dispatch -- --nocapture`

## Commit

- Commit after the ticket passes verification.
