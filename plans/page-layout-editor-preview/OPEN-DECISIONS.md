# Page Layout Editor Open Decisions

This file tracks the remaining design points that still need a final decision
before the page-layout editor/preview work begins.

Do not implement code from this file directly. It is a discussion checklist
for the human and the implementation plan owner.

## Still Open

- The exact module boundary for the PDF-first renderer.
  - We agreed that `pdf-writer` is the PDF export backend.
  - We agreed that `pdfium-render` is the preview rasterization backend.
  - Recommendation: make `src/ui/workspace/page/render_plan.rs` the shared
    source of truth for page composition and pagination, then call into it
    from a dedicated PDF export module and a dedicated preview rasterizer
    module.
  - Suggested file split:
    - `src/ui/workspace/page/render_plan.rs` for the pure page plan model
    - `src/export/pdf.rs` for `pdf-writer` serialization
    - `src/ui/workspace/page/pdf_preview.rs` for `pdfium-render` rasterization

- The exact preview rasterization pipeline.
  - We know the preview is derived from the PDF output path.
  - Recommendation: derive `PageRenderPlanV1`, serialize it with
    `pdf-writer`, open the bytes with `pdfium-render`, rasterize each page into
    an RGBA bitmap, and upload that bitmap to GTK as a texture or image
    surface.
  - Recommendation: cache previews by render-plan hash, page index, and
    zoom/DPI.
  - Suggested in-memory handoff:
    - `Vec<u8>` for the generated PDF bytes
    - `Vec<u8>` or `image::RgbaImage` for the rasterized page buffer
    - GTK texture/image surface only after rasterization succeeds

- The final selection data model for the page set editor.
  - We know widgets own their selectable sub-components.
  - We know the editor owns the selection state.
  - Recommendation: use a single selection enum with variants for top-level
    widgets and sub-components, then store the active selection as a vector of
    those targets plus an anchor and scope value.
  - Suggested exact types:
    - `SelectionTargetV1`
    - `SelectionScopeV1`
    - `SelectionStateV1`
  - Suggested shape:
    - `SelectionTargetV1::Widget { widget_id: String }`
    - `SelectionTargetV1::SubComponent { widget_id: String, component_id: String }`
    - `SelectionScopeV1::Widgets`
    - `SelectionScopeV1::SubComponents { widget_id: String }`
    - `SelectionStateV1 { selected: Vec<SelectionTargetV1>, anchor: Option<SelectionTargetV1>, scope: SelectionScopeV1 }`

- The exact widget-sub-component API.
  - We know the first click selects the widget itself.
  - We know subsequent clicks are passed to the selected widget for hit
    testing.
  - Recommendation: let widgets report selectable children and perform
    hit-testing, but keep the active selection state in the page set editor.
    The editor should ask the widget for selectable nodes and use that data to
    build the tree view.
  - Suggested exact trait surface:
    - `selectable_sub_components(&self) -> Vec<SelectableNodeV1>`
    - `hit_test_sub_component(&self, point: PointV1) -> Option<SelectionTargetV1>`
    - `editable_sub_component_properties(&self) -> Vec<EditablePropertyV1>`
  - Suggested node shape:
    - `SelectableNodeV1 { id: String, label: String, children: Vec<SelectableNodeV1> }`

- The render-plan mutability model.
  - We know the page-set editor must render continuation pages to the right.
  - Recommendation: keep `PageLayoutV1` as the source of truth and regenerate
    `PageRenderPlanV1` whenever the logical layout changes. Keep transient
    editor state for selection, drag state, zoom, and pan only.
  - Suggested transient editor state:
    - selected widgets/sub-components
    - current drag handle
    - viewport zoom
    - viewport pan
    - current page-set index
  - Suggested render-context fields passed to widgets:
    - `page_index`
    - `page_count`
    - `page_role`
    - `is_primary_page`
    - `is_continuation_page`

- The exact preview/edit flow entry point.
  - We know the page layout starts at the rendered page set selector.
  - Recommendation: start the page-layout area in rendered-grid mode and
    expose a clear top-level "Edit Layout" action that enters the page-set
    selector and then the editor.

## Already Decided

- The page-set editor tree uses deprecated `GtkTreeView` for the v1
  implementation, with the understanding that it can be replaced later if GTK5
  compatibility becomes necessary.
- The left sidebar should use the same visual treatment as the right inspector
  sidebar, including a clear separator from the center canvas and matching
  pane framing.
- `Current Date` should be treated as a distinct page widget type.
- `Report Title` should remain a normal text frame preset whose initial text
  is derived from the query name, so the user can edit it later like any other
  text frame.
- The page-set editor should expose behavior toggles in the top bar, including
  snap-to-grid and snap-to-objects, while page-widget property editing stays in
  the right sidebar.
- The page-set editor should not keep the old font/size/bold/italic/underline
  toolbar once the right sidebar owns widget property editing.
- Margin gutter markers should use thin right-angle corner guides aligned to
  the page margins.
- The editor toolbar should also expose a grid overlay toggle that shows light
  grid lines at the current snap increment.
- Mouse dragging and resizing should snap to nearby objects when snap-to-objects
  is enabled, with a slightly larger tolerance than the grid snap tolerance.
- Mouse dragging and resizing should also snap to a page-size-based grid when
  snap-to-grid is enabled:
  - metric page sizes snap at 1 mm increments
  - US page sizes snap at 1/8 inch increments
- The grid overlay should originate from the top-left page margin corner, and
  may extend through the margin area so the user can snap to the page origin
  precisely.
- The editor should also expose a snap-to-margins toggle.
- Margin snapping should have more resistance than grid or object snapping.
  Recommended behavior:
  - snap to the margin when the cursor is within 3 mm while moving from the
    inside of the page
  - continue snapping back to the margin line up to 5 mm away if the drag
    keeps moving past the margin line
- Margin snapping should also resist resizing past the page margins so the user
  does not accidentally overshoot the edge while dragging a handle.
- The page-set editor should also expose a snap-to-grid toggle, a
  snap-to-objects toggle, a snap-to-margins toggle, and a grid-overlay toggle.
- The page-set editor should keep using the top bar for editor-behavior toggles
  and keep widget property editing in the right sidebar.
- The add-widget popup should list the real page widget types:
  - `Text`
  - `Current Date`
  - `Line`
  - `Image`
  - `Query Table`
- `Report Title` should remain a default-layout preset for a text frame, not a
  separate add-widget choice.
- The PDF writer crate is `pdf-writer`.
- The PDF preview rasterizer is `pdfium-render`.
- Continuation pages are widget-owned: each widget reports how many pages wide
  it needs.
- The page-set editor should show only the primary page plus any right-side
  continuation pages.
- Query table column stable IDs should initially use the query result field
  index plus field name.
- Query table columns should keep hidden state and width when hidden.
- Hidden query-table columns should be restorable into the right-most edge of
  the table.
- The inspector should show only properties shared by all selected widgets.
- Mixed-value inspector fields should display `varies` in a subdued style.
- Typing over a mixed-value field should apply the new value to all selected
  widgets.
- Preview caching should be keyed by render-plan hash, page index, and
  zoom/DPI.
- The page-set editor should own selection state while widgets own selectable
  child definitions and hit testing.
- `PageLayoutV1` should remain the source of truth, with `PageRenderPlanV1`
  regenerated from it when the logical layout changes.
- Query-table header/body styles should use `TableTextStylePreference` values,
  matching the existing app preference model so the editor can reuse the same
  enable/disable + style payload structure.
- Query-table column identity should initially be derived from the result
  field index plus field name, and later can be replaced if a more stable
  internal column id becomes available.
