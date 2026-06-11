# Ticket 016: Widget render dispatch and legacy bridge

## Goal

Add the widget renderer dispatch layer and a legacy bridge so the shared renderer can call widget implementations one at a time without forcing an all-at-once migration.

## Scope

- Create `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`.
- Define a registry type named `PageRenderableWidgetRegistryV1` that maps `PageRenderWidgetKindV1` values to boxed `PageRenderableWidgetV1` implementations.
- Add a helper named `render_page_widget` that:
  - accepts the widget kind
  - accepts the page render context
  - accepts the optional widget slice context
  - accepts a mutable draw sink
  - dispatches to the registered widget implementation
- Add a fallback helper named `render_page_widget_with_legacy_fallback` that calls the registry first and then falls back to the existing kind-based legacy helper when the widget has not yet been migrated.
- Keep the dispatch layer backend-neutral.
- Export the new module from `src/ui/workspace/page_layout/renderer/mod.rs`.

## Checklist

- [ ] Create the widget dispatch module.
- [ ] Add the widget renderer registry type.
- [ ] Add the registry-based render helper.
- [ ] Add the legacy fallback render helper.
- [ ] Export the module from `renderer/mod.rs`.
- [ ] Add doc comments on the registry and helper functions.
- [ ] Add unit tests for registry dispatch and legacy fallback behavior.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`
- Add these tests:
  - `widget_dispatch_uses_the_registered_renderer_when_available`
  - `widget_dispatch_falls_back_to_the_legacy_helper_when_not_registered`
  - `widget_dispatch_rejects_unknown_widget_kinds_without_backend_types`
- Expected behavior:
  - a registered renderer is called instead of the legacy helper
  - an unregistered widget kind uses the legacy fallback path
  - unknown kinds return an error without needing any backend-specific object

## Verification

- `cargo test ui::workspace::page_layout::renderer::widget_dispatch -- --nocapture`

## Commit

- Commit after the ticket passes verification.
