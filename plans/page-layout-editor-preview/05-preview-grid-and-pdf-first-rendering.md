# 05 Preview Grid and PDF-First Rendering

Expected end state: `cargo build` should pass. The new tests in this file
should pass.

This ticket changes the user-facing flow:

- the default page-layout view is a rendered page grid
- the in-app preview uses the same page render pipeline as PDF output
- the page-set editor only appears after entering edit mode

## Files To Modify

- `src/ui/workspace/mod.rs`
- `src/ui/workspace/page/mod.rs`
- `src/ui/workspace/page/preview_renderer.rs`
- `src/ui/workspace/page/editor.rs`
- `src/ui/workspace/page/render_plan.rs`
- `src/export/pdf.rs` (new) if the project needs a shared PDF rendering entry
  point

## Exact Changes

- [x] Add a new page-grid preview view that renders the derived print pages as
  thumbnails or canvas tiles.
- [x] Make the preview grid the default landing view for the page-layout
  workspace.
- [x] Keep the page-set editor behind an explicit edit-mode transition.
- [x] In the page-set editor, render only:
  - the leftmost fully editable page
  - any continuation pages to the right that are required by a widget
- [x] Do not render continuation pages below the main page row in the editor.
- [x] Dim continuation pages so it is obvious they are derived copies.
- [x] Make the in-app preview use the PDF renderer output instead of a separate
  preview-specific renderer.
- [x] Use `Vec<u8>` for the generated PDF bytes and `image::RgbaImage` for the
  rasterized page bitmap before the image is uploaded to GTK.
- [x] If the PDF renderer produces a page sequence, the preview grid must use
  the same page sequence without re-deriving a different order.
- [x] Keep the editor renderer separate from the PDF/preview renderer. The
  editor renderer may still support selection, dragging, and resizing, but it
  must not be the source of truth for page pagination.
- [x] Add a clear entry point for switching between:
  - rendered preview grid
  - page-set selector
  - page-set editor

## Tests To Add

In `src/ui/workspace/page/preview_renderer.rs`, `src/ui/workspace/page/render_plan.rs`,
or a new test module near the new preview grid code, add:

### `preview_grid_uses_the_same_render_plan_page_order_as_pdf_output`

- [x] Build a simple page layout with two pages.
- [x] Derive the render plan once.
- [x] Feed that plan to the preview grid code and the PDF render entry point.
- [x] Assert both use the same page order and the same page IDs.

### `page_set_editor_shows_primary_page_before_continuation_pages`

- [x] Build a query table wide enough to continue onto a second page.
- [x] Open the page-set editor view.
- [x] Assert the leftmost page is editable.
- [x] Assert the continuation page appears to the right.
- [x] Assert the continuation page is visually marked as derived or dimmed.

### `workspace_default_page_layout_view_opens_the_rendered_grid_first`

- [x] Start the workspace in a state with a page report selected.
- [x] Build the workspace view.
- [x] Assert the page-layout area starts in rendered-grid mode instead of the
  page-set editor.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
