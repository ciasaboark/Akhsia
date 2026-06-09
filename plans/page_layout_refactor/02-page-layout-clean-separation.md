# Page Layout Clean Separation

## Goal
Move the remaining page-layout code out of the deprecated `workspace/page/` path and into a cleaner `workspace/page_layout/` tree that separates:

- shared workspace utilities
- page-layout editor code
- page-layout renderer code
- shared page-layout helpers

The implementing agent must work these line items **one at a time, from top to bottom**. Do not skip ahead. Do not begin a lower item until the higher item is complete and checked off.

## Target Organization

The desired structure is:

- `workspace/common/`
- `workspace/table_layout/`
- `workspace/page_layout/common/`
- `workspace/page_layout/editor/`
- `workspace/page_layout/renderer/`

## Line Items

- [x] Move the active page-layout editor shell from `src/ui/workspace/page/editor.rs` to `src/ui/workspace/page_layout/editor/mod.rs`, then update callers to use the new path.
  - [x] Move the top-level editor shell entrypoint and shared editor state into `page_layout/editor/mod.rs`.
  - [x] Update imports so the workspace shell no longer depends on `workspace/page/editor.rs`.
  - [x] Delete `src/ui/workspace/page/editor.rs` after the new path is fully wired.

- [ ] Move the shared editor behavior helpers into `src/ui/workspace/page_layout/editor/`.
  - [x] Move canvas drawing code into `page_layout/editor/canvas.rs`.
  - [x] Move interaction, hit-testing, dragging, snapping, and cursor helpers into `page_layout/editor/interaction.rs`.
  - [x] Move selection-state helpers into `page_layout/editor/selection.rs`.
  - [x] Move the editor inspector shell into `page_layout/editor/inspector.rs` if it is still mixed into the main editor shell.
  - [x] Move the text-frame inspector shell into `page_layout/editor/widgets/text.rs`.
  - [x] Move the delete-selection workflow into `page_layout/editor/inspector.rs`.

- [x] Move the page-set browser/editor subtree into `src/ui/workspace/page_layout/editor/page_sets/`.
  - [x] Move `browser.rs` into the editor subtree.
  - [x] Move `details.rs` into the editor subtree.
  - [x] Move `page_set_editor.rs` into the editor subtree.
  - [x] Update the editor shell to call the new `page_layout/editor/page_sets` entrypoints directly.

- [x] Move the widget-specific editor modules into `src/ui/workspace/page_layout/editor/widgets/`.
  - [x] Move the current-date widget editor into `editor/widgets/current_date.rs`.
  - [x] Move the image widget editor into `editor/widgets/image.rs`.
  - [x] Move the text widget editor into `editor/widgets/text.rs`.
  - [x] Move the query-table widget editor into `editor/widgets/query_table/`.
  - [x] Move the query-table child editor helpers into `editor/widgets/query_table/child.rs`.
  - [x] Move the query-table inspector logic into `editor/widgets/query_table/inspector.rs`.
  - [x] Move the query-table selection logic into `editor/widgets/query_table/selection.rs`.
  - [x] Move the query-table style-control builders into `editor/widgets/query_table/controls.rs`.

- [x] Move the standalone editor windows into `src/ui/workspace/page_layout/editor/windows/`.
  - [x] Move the image source wizard into `editor/windows/image_source_wizard.rs`.
  - [x] Move any other modal editor windows into the same subtree if they are still in the root of `page_layout/`.

- [x] Move shared page-layout helpers to the correct shared module.
  - [x] Move shared page/editor logic used by both editor and renderer into `src/ui/workspace/page_layout/common/`.
  - [x] Move `layout_adapter.rs` into `page_layout/common/layout_adapter.rs` if it is still shared by both the editor and renderer.
  - [x] Move `render_plan.rs` into `page_layout/renderer/render_plan.rs` so renderer-specific logic stays with the renderer tree.
  - [x] Move shared query-table pagination helpers into `page_layout/common/query_table.rs` only.

- [x] Clean up the renderer subtree under `src/ui/workspace/page_layout/renderer/`.
  - [x] Keep `renderer/pdf.rs` as the PDF export implementation.
  - [x] Keep `renderer/preview.rs` as the preview rendering implementation.
  - [x] Keep `renderer/query_table.rs` as query-table renderer helpers.
  - [x] Remove any remaining renderer-related compatibility shims under `workspace/page/` once the new paths are wired.

- [x] Remove the deprecated `workspace/page/` compatibility path after all callers have been updated.
  - [x] Delete `src/ui/workspace/page/mod.rs` once it no longer owns any real code.
  - [x] Delete any remaining `workspace/page/*.rs` files that only re-export `page_layout` code.
  - [x] Keep only the actual implementation modules under `workspace/page_layout/`.

## Working Rules

- Finish one line item before starting the next.
- Keep the build green after each completed line item if possible.
- If a line item requires a temporary breakage to complete, finish the item end-to-end before moving on.
- Update this file and mark the completed line item with `[x]` only after the code change is done and verified.
