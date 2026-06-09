# Page Layout Refactor

## Summary
Refactor the page-layout feature into a clearer module tree that separates:

- page-set browsing
- page-set editing
- page-layout rendering/preview/PDF generation
- shared common logic
- widget-specific modules
- standalone window modules such as the image import wizard

The goal is to keep the editor code focused on interaction, keep renderer code focused on output composition, and move repeated or cross-cutting helpers into a shared `common/` module.

## Guiding Rules

- Keep widgets broken out into separate modules.
- Keep standalone windows broken out into separate modules.
- Keep editor-specific widgets separate from renderer-specific widgets.
- Put shared logic into `common/` only when both editor and renderer need it.
- If a helper group is short and tightly related, keep it in one helper file.
- If a helper group grows large or has multiple responsibilities, split it into separate helper files.
- Do not change persisted report data formats unless a ticket explicitly says to do so.
- Do not move unrelated non-page-layout code into this refactor.

## Target Module Layout

The exact filenames can be adjusted if the codebase already has a stronger naming convention, but the split should follow this shape:

```text
src/ui/workspace/page_layout/
  mod.rs
  common/
    mod.rs
    geometry.rs
    pagination.rs
    query_table.rs
    selection.rs
    preview.rs
  page_sets/
    mod.rs
    browser.rs
    details.rs
  editor/
    mod.rs
    page_set_editor.rs
    widgets/
      mod.rs
      image.rs
      text.rs
      current_date.rs
      line.rs
      query_table/
        mod.rs
        frame.rs
        column.rs
        header.rs
        body.rs
        selection.rs
        styling.rs
        pagination.rs
    windows/
      mod.rs
      image_import.rs
      attachments_manager.rs
  renderer/
    mod.rs
    preview.rs
    pdf.rs
    widgets/
      mod.rs
      image.rs
      text.rs
      current_date.rs
      line.rs
      query_table/
        mod.rs
        frame.rs
        column.rs
        header.rs
        body.rs
        pagination.rs
```

The code does not have to land in exactly these paths, but it should be organized along these boundaries.

## What Belongs Where

### `page_layout/mod.rs`
- Top-level module entry point for the page-layout feature.
- Re-export the public/used editor, renderer, common, and page-set helpers.
- Keep this file thin.

### `page_layout/common/`
Shared logic that is used by both editor and renderer.

Suggested responsibilities:

- page size and page-space geometry helpers
- query-table stable column reconciliation
- query-table runtime row/column pagination math
- hit-testing helpers that do not depend on GTK widget state
- any preview/PDF shared mapping logic
- shared selection target utilities if both editor and tree need them

Likely files:

- `geometry.rs`
  - page dimensions
  - page coordinate conversion
  - margin math
- `pagination.rs`
  - row/column slicing
  - page count helpers
  - continuation page math
- `query_table.rs`
  - stable IDs
  - reconciliation
  - runtime row/column matching
  - query-result metadata helpers
- `selection.rs`
  - selection scope helpers if the editor and tree both use them
- `preview.rs`
  - helpers shared by preview and PDF rendering

### `page_layout/page_sets/`
The page-set browser and details view.

Responsibilities:

- list page sets
- add/delete/modify page sets
- show page-set details
- keep browser-level widgets separate from the page-set editor

Likely files:

- `browser.rs`
  - page-set card grid
  - selection of page sets
  - add/delete actions
- `details.rs`
  - the sidebar/details panel for the selected page set

### `page_layout/editor/`
The editor for one specific page set.

Responsibilities:

- page canvas
- widget selection
- inspector state
- editor-side widget rendering
- edit history
- keyboard/mouse interactions
- image import wizard window
- attachment manager window later

Likely files:

- `page_set_editor.rs`
  - high-level editor shell for one page set
  - owns the canvas, sidebar, tree, and editing behavior
- `widgets/`
  - one file per editor widget type
  - query-table editor widget gets its own submodule tree
- `windows/`
  - standalone dialogs/windows with request/response behavior

### `page_layout/editor/widgets/query_table/`
The query-table editor widget should be its own mini-feature.

Suggested responsibilities:

- draw the table widget
- child-component hit testing
- widget-level selection
- child-level selection
- hidden column restore behavior
- header/column styling controls
- query-table-specific editor footer/actions

Likely files:

- `frame.rs`
  - the top-level query-table widget frame editor behavior
- `column.rs`
  - column model access and update helpers
- `header.rs`
  - header cell selection/styling helpers
- `body.rs`
  - body column selection/styling helpers
- `selection.rs`
  - query-table child selection rules
- `styling.rs`
  - shared text/border/alignment controls for header/body children
- `pagination.rs`
  - editor-side page continuation calculations if needed

### `page_layout/editor/windows/`
Standalone modal windows owned by the editor.

Suggested responsibilities:

- add-image wizard
- future attachments manager
- any other self-contained dialog that returns a result

The image import wizard should be a separate module and should return a result enum instead of mutating editor state directly.

Suggested result shape:

- `Cancelled`
- `Link { path, path_kind }`
- `Embed { png_bytes, source_dimensions, resized_dimensions, estimated_size }`

### `page_layout/renderer/`
Preview and PDF rendering.

Responsibilities:

- build the preview renderer
- build the PDF exporter
- share widget render helpers where practical
- keep rendering logic out of the editor

Likely files:

- `preview.rs`
  - thumbnail rendering
  - Cairo fallback preview
- `pdf.rs`
  - PDF export content generation

### `page_layout/renderer/widgets/query_table/`
The query-table render widget should also be its own mini-feature.

Suggested responsibilities:

- render frame
- render headers
- render body rows
- render horizontal continuation pages
- render vertical continuation pages
- keep preview and PDF rendering aligned

Likely files:

- `frame.rs`
  - top-level query-table renderer
- `column.rs`
  - column width/page-slice helpers
- `header.rs`
  - header drawing logic
- `body.rs`
  - data row drawing logic
- `pagination.rs`
  - shared row/column page slice logic for rendering

## Refactor Order

Implement this in slices so the app stays easy to build and verify.

### Phase 1: Introduce the new module roots
- Create the new `page_layout/` module tree.
- Keep the existing code working by re-exporting old names from the new module root.
- Move only trivial shared helpers first.

### Phase 2: Split common logic
- Move query-table reconciliation and pagination helpers into `common/query_table.rs` and `common/pagination.rs`.
- Move page-size and geometry helpers into `common/geometry.rs`.
- Keep tests with the helpers they belong to.

### Phase 3: Split the editor
- Move the page-set browser into `page_sets/browser.rs`.
- Move the page-set details panel into `page_sets/details.rs`.
- Move the page-set editor shell into `editor/page_set_editor.rs`.
- Split the image import wizard into `editor/windows/image_import.rs`.
- Split the query-table editor widget into `editor/widgets/query_table/`.

### Phase 4: Split the renderer
- Move the preview renderer into `renderer/preview.rs`.
- Move the PDF builder into `renderer/pdf.rs`.
- Split the query-table rendering pieces into `renderer/widgets/query_table/`.

### Phase 5: Clean up imports and public re-exports
- Update `mod.rs` files to re-export only the APIs the rest of the codebase needs.
- Remove stale imports from the old module locations.
- Keep `src/ui/workspace/page/` as a compatibility shim only if needed during the transition.

## Completed So Far

- [x] Move shared geometry helpers into `common/geometry.rs`.
- [x] Move shared query-table pagination helpers into `common/query_table.rs`.
- [x] Split the standalone image import wizard into `image_source_wizard.rs`.
- [x] Split the query-table widget painter into `query_table_widget.rs`.
- [x] Move shared image attachment display-label logic into `common/image.rs`.
- [x] Split the page-set browser and details panel into `page_sets/browser.rs` and `page_sets/details.rs`.
- [x] Split the page-set editor shell into `page_sets/page_set_editor.rs`.
- [x] Split the query-table editor inspector and child styling controls into `query_table_editor.rs`.

## Exact Work Items

- [x] Create the new `page_layout/` module root and re-export the current page-layout entry points from there.
- [x] Move shared geometry and pagination helpers into a `common/` module.
- [x] Move query-table stable ID/reconciliation logic into a shared common module.
- [x] Split the query-table editor widget into separate child modules.
- [x] Split the image import wizard into its own standalone window module.
- [x] Split preview and PDF renderer code into renderer-specific modules.
- [x] Split the query-table renderer into separate child modules.
- [x] Update tests so each helper/widget module keeps its own regression coverage.
- [x] Verify the refactor preserves behavior with `cargo build` and `cargo test`.

## Testing Strategy

After each phase:

- run `cargo build`
- run `cargo test`
- keep helper tests close to the module they validate

Specific test expectations:

- query-table reconciliation still keeps stable columns first and appends new columns to the right
- page-set browser selection and details behavior still work
- query-table selection and inspector scope behavior still work
- preview and PDF still use the same row/column slice contract
- the image import wizard still returns the same result variants

## Notes

- The existing implementation does not have to be torn apart all at once.
- If a helper is shared by editor and renderer, it should move into `common/`.
- If a helper is only used by a single widget family, it should live beside that widget family.
- Standalone windows should have a single module that owns the window lifecycle and returns a structured result.

## Remaining Refactor Backlog

These are the next clean-separation slices that are still worth doing even though the feature-level plan items are complete:

- [x] Remove the obsolete one-line compatibility stubs under `src/ui/workspace/page/` now that the active page-layout code lives under `page_layout/`.
- [x] Move the image-frame inspector and image-specific update helpers out of `editor.rs` into `image_widget.rs`.
- [x] Move the current-date widget inspector and editing helpers out of `editor.rs` into `current_date_widget.rs`.
- [x] Remove the dead current-date helper block from `editor.rs` after extracting `current_date_widget.rs`.
- [x] Move the shared `layout_adapter.rs` and `query_table_editor.rs` implementation modules under `page_layout/` and leave `page/` as compatibility wrappers for the remaining callers.
- [x] Remove the obsolete compatibility `src/ui/workspace/page/preview_renderer.rs` module after moving the renderer logic into `renderer/`.
- [x] Migrate the workspace shell to call `page_layout::build_page_layout_widget` and `page_layout::CAPABILITIES` so `page_layout/` is the primary page-layout entry point.
- [x] Move `page_set_card.rs`, `widget_tree.rs`, `selection.rs`, and `geometry_controls.rs` under `page_layout/` and leave deprecated wrappers under `page/`.
- [x] Move the renderer modules under `page_layout/renderer/` so the active renderer entry points live under the non-deprecated page-layout tree.
- [x] Move the current-date widget, image widget, and image source wizard modules under `page_layout/` and leave deprecated wrappers under `page/`.
- [x] Move `query_table_widget.rs` and `render_plan.rs` under `page_layout/` and leave deprecated wrappers under `page/`.
- [x] Move the page-set browser, details panel, and page-set editor shell into `page_layout/page_sets/` and leave a compatibility wrapper under `page/page_sets/`.
- [x] Extract the shared text-frame helper routines into `page_layout/text_widget.rs`.
- [ ] Split `src/ui/workspace/page/editor.rs` into a small page-set editor shell plus separate submodules for editor widgets, nested inspectors, selection handling, and standalone windows.
  - [x] Extract the page canvas drawing helpers into `src/ui/workspace/page_layout/editor_canvas.rs`.
  - [x] Extract the shared editor interaction, hit-testing, and drag/snap helpers into `src/ui/workspace/page_layout/editor_interaction.rs`.
  - [ ] Extract the remaining editor selection routing and scope helpers into `src/ui/workspace/page_layout/editor/selection.rs`.
  - [ ] Extract the remaining editor inspector dispatch and shared inspector-building helpers into `src/ui/workspace/page_layout/editor/inspector.rs`.
  - [ ] Extract the remaining editor widget-specific inspector modules into `src/ui/workspace/page_layout/editor/widgets/`.
  - [ ] Extract any remaining standalone editor modal/window flows into `src/ui/workspace/page_layout/editor/windows/`.
- [ ] Split `src/ui/workspace/page/query_table_editor.rs` into smaller query-table editor modules so selection parsing, hidden-column restore, style application, and inspector building do not all live in one file.
  - [x] Extract the reusable query-table child selection/style/restore helpers into `src/ui/workspace/page_layout/query_table_child.rs`.
  - [x] Extract the reusable query-table style-control builders into `src/ui/workspace/page_layout/query_table_editor_controls.rs`.
  - [x] Extract the query-table inspector builder and nested widget/column style application helpers into `src/ui/workspace/page_layout/query_table_editor/inspector.rs`.
  - [x] Extract the query-table selection-routed UI behavior into `src/ui/workspace/page_layout/query_table_editor/selection.rs`.
- [x] Split `src/ui/workspace/page/layout_adapter.rs` so page-set assembly stays separate from live query-result reconciliation and query-table runtime metadata plumbing.
- [x] Remove or replace the obsolete compatibility `src/ui/workspace/page/preview_renderer.rs` module so there is only one active preview-renderer implementation path.
- [x] Move any remaining editor-only helper modules, such as `geometry_controls.rs`, under the page-layout sub-tree if they are not shared by the renderer.
- [x] Move query-table render-plan-specific tests and helpers fully beside the renderer/query-table code so `render_plan.rs` only owns generic page-plan logic.

## Related Plan File

- [02-page-layout-clean-separation.md](./02-page-layout-clean-separation.md)
  - This is the next implementation queue.
  - Work it strictly top to bottom.
