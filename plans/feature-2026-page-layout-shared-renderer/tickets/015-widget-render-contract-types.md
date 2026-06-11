# Ticket 015: Widget render contract types

## Goal

Define the shared widget render contract types and backend-neutral draw operations that widgets can use to paint themselves.

## Scope

- Create `src/ui/workspace/page_layout/renderer/widget_render_contract.rs`.
- Define `PageRenderDrawOpV1` in that file with these variants:
  - `SaveState`
  - `RestoreState`
  - `ClipRect { rect: RectV1 }`
  - `FillRect { rect: RectV1, color: String }`
  - `StrokeRect { rect: RectV1, color: String, line_width: f64 }`
  - `DrawText { text: String, style: TextStyleV1, x: f64, y: f64 }`
  - `DrawLine { x1: f64, y1: f64, x2: f64, y2: f64, color: String, line_width: f64 }`
  - `DrawImage { rect: RectV1, source_id: String }`
- Define `PageRenderDrawSinkV1` as a trait with a method named `push_op(&mut self, op: PageRenderDrawOpV1)`.
- Define `PageRenderableWidgetV1` as a trait with a method named `render_widget` that accepts:
  - `&PageRenderContextV1`
  - `Option<&PageRenderWidgetSliceContextV1>`
  - `&mut dyn PageRenderDrawSinkV1`
- Add a small helper struct named `PageRenderDrawSinkRecorderV1` in the same file for tests.
- Export the new module from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Keep the contract backend-neutral and do not expose Cairo, PDF writer, GTK, or texture types.

## Checklist

- [x] Create the new widget-render-contract module.
- [x] Define the abstract draw operation enum.
- [x] Define the draw sink trait.
- [x] Define the widget render trait.
- [x] Add the test-only recording sink helper.
- [x] Export the module from `renderer/mod.rs`.
- [x] Add doc comments on the types and trait methods.
- [x] Add unit tests for the draw sink and trait surface.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/widget_render_contract.rs`
- Add these tests:
  - `page_render_draw_sink_recorder_collects_abstract_draw_operations`
  - `page_render_widget_trait_accepts_backend_neutral_context_and_slice_context`
  - `page_render_widget_trait_does_not_require_backend_specific_types`
- Expected behavior:
  - the recorder stores the draw operations in the order they were pushed
  - a dummy widget implementation can render using only the shared context and optional slice context
  - the contract compiles without any backend-specific draw types in the caller

## Verification

- `cargo test ui::workspace::page_layout::renderer::widget_render_contract -- --nocapture`

## Commit

- Commit after the ticket passes verification.
