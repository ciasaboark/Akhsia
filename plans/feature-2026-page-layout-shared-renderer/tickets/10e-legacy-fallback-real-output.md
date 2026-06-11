# Ticket 10e: Legacy fallback real output

## Goal

Replace the remaining placeholder-style behavior in `render_page_widget_legacy(...)` with real legacy rendering output so the fallback bridge preserves the actual widget semantics for every built-in page object kind.

## Scope

- Update `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`.
- Keep `render_page_widget_with_legacy_fallback(...)` registry-first.
- Replace the placeholder rendering inside `render_page_widget_legacy(...)` with the real legacy output for the built-in widget kinds that are already represented in `PageObjectKindV1`:
  - `TextFrame`
  - `CurrentDate`
  - `Watermark`
  - `Line`
  - `ImageFrame`
  - `QueryTable`
- For `TextFrame`, render the text runs using the same text-layout decisions already used by the renderer helpers rather than only the first run.
- For `CurrentDate`, render the actual date text formatting that the renderer uses elsewhere instead of a synthetic placeholder prefix.
- For `Watermark`, render the configured watermark content using the same watermark behavior used by the rest of the renderer.
- For `Line`, render the line geometry using the widget stroke width and bounds.
- For `ImageFrame`, resolve the image source and draw the image content instead of a placeholder rectangle.
- For `QueryTable`, render the table content using the query-table helpers instead of only drawing the query name.
- Keep the fallback bridge backend-neutral at the dispatch level and use the existing sink operations for output.
- Return a clear `PageRenderError` only if a built-in widget kind cannot be rendered by the legacy bridge for a specific data reason.

## Checklist

- [ ] Replace the placeholder-only rendering in `render_page_widget_legacy(...)` with real widget output for the built-in kinds.
- [ ] Preserve the registry-first dispatch behavior.
- [ ] Keep error handling explicit when a built-in kind cannot be rendered because the widget data is incomplete or invalid.
- [ ] Add doc comments on any new helper functions.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`
- Add these tests:
  - `widget_dispatch_legacy_fallback_renders_text_frame_content`
  - `widget_dispatch_legacy_fallback_renders_current_date_content`
  - `widget_dispatch_legacy_fallback_renders_watermark_content`
  - `widget_dispatch_legacy_fallback_renders_line_content`
  - `widget_dispatch_legacy_fallback_renders_image_frame_content`
  - `widget_dispatch_legacy_fallback_renders_query_table_content`
- Expected behavior:
  - each built-in widget kind produces content that matches its widget data instead of a generic placeholder
  - the fallback bridge still renders when the registry has no renderer for the kind
  - the test suite fails if the fallback bridge regresses back to placeholder-only output

## Verification

- `cargo test ui::workspace::page_layout::renderer::widget_dispatch -- --nocapture`

## Commit

- Commit after the ticket passes verification.
