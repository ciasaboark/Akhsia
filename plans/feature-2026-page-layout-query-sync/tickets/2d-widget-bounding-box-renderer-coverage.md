# Ticket 007: Widget bounding-box renderer coverage

## Goal

Ensure every widget kind in the shared renderer can at least draw a bounding box when it does not yet have a polished visual renderer.

## Scope

- Add or extend the shared renderer fallback path so every widget kind can emit a bounding box.
- Keep the fallback output consistent enough for page thumbnails and renderer smoke tests.
- Leave the actual widget-specific visual polish for later tickets.
- Preserve the current backend-neutral renderer contract while widening fallback coverage.
- Make the fallback path explicit for `TextFrame`, `CurrentDate`, `Watermark`, `Line`, `ImageFrame`, and `QueryTable`.

## Types and helpers

- Add `WidgetBoundingBoxStyleV1` with at least:
  - `stroke: StrokeV1`
  - `padding_points: f64`
- Add `fn render_widget_bounding_box(draw_sink: &mut dyn PageRenderDrawSinkV1, widget: &PageRenderWidgetV1, style: &WidgetBoundingBoxStyleV1)`.
- Add `fn render_page_widget_with_bounding_box_fallback(...) -> Result<(), PageRenderError>` or extend `render_page_widget_with_legacy_fallback` so the fallback path draws a box for every supported widget kind.
- Make the bounding-box helper draw the rectangle before any legacy content so the output still shows a visible page boundary even when the visual renderer is minimal.
- Keep the same geometry in preview and PDF so the parity tests can compare the fallback path directly.

## Files likely involved

- `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`
- `src/ui/workspace/page_layout/renderer/preview.rs`
- `src/ui/workspace/page_layout/renderer/pdf.rs`
- `src/ui/workspace/page_layout/renderer/tests.rs`

## Checklist

- [ ] Add the bounding-box fallback path.
- [ ] Ensure each widget kind resolves to a fallback renderer when no full renderer exists.
- [ ] Add doc comments on the fallback path and any helper types.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - every widget kind can render at least a bounding box
  - unsupported or unmigrated widget kinds still behave predictably
  - the renderer smoke tests continue to pass with the fallback path in place
  - preview and PDF continue to use the same fallback geometry

## Verification

- `cargo test ui::workspace::page_layout::renderer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
