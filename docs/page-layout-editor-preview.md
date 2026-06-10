# Page Layout Editor and Preview

Akhsia's page-layout workspace is now organized around a print-oriented render
plan rather than direct GTK widget drawing.

## Rendering Model

- `src/ui/workspace/page/render_plan.rs` derives a `PageRenderPlanV1` from the
  saved page layout.
- `pdf-writer` serializes that render plan into PDF bytes.
- `pdfium-render` rasterizes the generated PDF back into preview textures.
- The preview grid and the PDF export path both consume the same derived page
  order.

This keeps the in-app preview and the exported document aligned. The editor is
not the source of truth for pagination.

## Preview Grid

- The default page-layout landing view is a rendered preview grid.
- Page-set cards now use PDF-backed thumbnails instead of a separate
  preview-only renderer.
- The preview grid uses the derived render-plan page order directly.

## Page-Set Editor

- The page-set editor remains a separate edit mode behind the page-set browser.
- The editor renders the primary page on the left and horizontal continuation
  pages to the right when widgets require more width.
- Continuation pages are dimmed so they read as derived copies.
- Widgets that do not continue onto the next horizontal page do not drive the
  continuation layout.
- The page-set editor top bar is reserved for editor behavior toggles such as
  snap-to-grid, snap-to-objects, snap-to-margins, and grid overlay visibility.
- Page-widget property editing lives in the right sidebar, so the old
  text-formatting toolbar is no longer part of the page-layout editor chrome.
- Margin guides use thin right-angle corner markers at the page margins.
- Dragging and resizing with the mouse can snap either to the page grid or to
  nearby objects, depending on the enabled editor toggle.
- The grid overlay begins at the top-left page margin corner so the page origin
  remains snap-targetable even when the margins are visible.

## Widget Tree and Inspector

- The page-set editor exposes a widget tree in the left sidebar.
- Widgets can expose selectable sub-components such as query-table headers and
  columns.
- The right sidebar is selection-aware and can edit multiple widgets at once
  when they share supported properties.
- Mixed values show a `varies` placeholder, and typing over that placeholder
  applies the new value to every selected widget that supports the field.
- The editor treats `Current Date` as its own page widget type.
- `Report Title` is not a separate widget type; it is a normal text frame
  preset whose text is initialized from the query name and can later be edited
  like any other text frame.

## Widget Creation

- The page-set editor will add widgets from a popup in the tree header.
- The available widget types are `Text`, `Current Date`, `Line`, `Image`, and
  `Query Table`.

## Query Tables

- Query-table columns persist stable IDs, width, visibility, and separate
  header/body text style payloads.
- Hidden columns remain in the model and stay out of the rendered page slices.
- Column width changes repaginate horizontally when the next column no longer
  fits.

## Relationship To Other Docs

- [`report-file-format.md`](./report-file-format.md) describes the logical JSON
  report payload.
- [`akh-wrapper-file-format.md`](./akh-wrapper-file-format.md) describes the
  binary `.akh` wrapper.
