# Ticket 004: Widget render contract

## Goal

Define the shared widget render contract and the backend-neutral draw sink that widgets use to emit rendering work.

## Scope

- Add `PageRenderableWidgetV1` in `src/ui/workspace/page_layout/renderer/widget_render_contract.rs`.
- Add `PageRenderDrawSinkV1` in the same module so widgets can emit abstract drawing operations without naming backend-specific types.
- Add the small set of abstract draw operations the contract needs for the widgets already in this plan:
  - clipping
  - text drawing
  - line drawing
  - rectangle drawing
  - image drawing
- Require the widget render contract to accept `PageRenderContextV1` and `PageRenderWidgetSliceContextV1`.
- Keep Cairo, pdf-writer, GTK, and texture types out of the contract surface.
- Add a small dummy widget and a recording sink in the module tests so the contract can be exercised without a backend adapter.

## Checklist

- [ ] Add the widget render trait.
- [ ] Add the backend-neutral draw sink trait.
- [ ] Add a dummy widget and recording sink for tests.
- [ ] Add doc comments on the contract types and methods.
- [ ] Add unit tests for the contract surface.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/widget_render_contract.rs`
- Add these tests:
  - `page_render_widget_contract_accepts_backend_neutral_context`
  - `page_render_widget_contract_can_be_implemented_by_a_dummy_widget`
  - `page_render_draw_sink_can_record_abstract_draw_calls_without_backend_types`
- Expected behavior:
  - a widget implementation can render with the shared context and slice context alone
  - a dummy widget can be compiled and exercised against the contract in a unit test
  - the draw sink records abstract operations without requiring backend-specific types

## Verification

- `cargo test ui::workspace::page_layout::renderer::widget_render_contract -- --nocapture`

## Commit

- Commit after the ticket passes verification.
