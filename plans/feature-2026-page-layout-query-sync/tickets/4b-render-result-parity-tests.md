# Ticket 013: Render-result parity tests

## Goal

Add regression coverage that proves the shared renderer, preview thumbnails, and PDF path still agree on the important page-layout details.

## Scope

- Add parity tests for page order.
- Add parity tests for continuation labels.
- Add parity tests for fallback bounding-box output.
- Add parity tests for visible thumbnail output on the browser path.
- Keep the tests focused on renderer/runtime behavior instead of editor behavior.

## Test shape

- Add one shared fixture builder that constructs a representative `PageRenderPlanV1` containing:
  - at least one `TextFrame`
  - at least one `CurrentDate`
  - at least one `ImageFrame`
  - at least one `Line`
  - at least one `Watermark`
  - at least one `QueryTable`
- Use that fixture to compare:
  - `render_plan_pages(...)`
  - `render_page_render_plan_to_pdf_bytes(...)`
  - `render_page_result_to_preview_widget(...)` or the underlying render-result conversion helper
- Keep the assertions at the page-order / label / draw-operation level so the tests stay stable across font rasterization changes.

## Files likely involved

- `src/ui/workspace/page_layout/renderer/tests.rs`
- `src/ui/workspace/page_layout/renderer/render_plan.rs`
- `src/ui/workspace/page_layout/renderer/preview.rs`
- `src/ui/workspace/page_layout/renderer/pdf.rs`

## Checklist

- [ ] Add page-order parity coverage.
- [ ] Add continuation-label parity coverage.
- [ ] Add fallback bounding-box parity coverage.
- [ ] Add visible-thumbnail parity coverage.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify preview, PDF, and shared renderer outputs stay aligned for the same page set.
- Prefer assertions on labels, draw operations, and page order rather than snapshotting the entire rendered bitmap.

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
