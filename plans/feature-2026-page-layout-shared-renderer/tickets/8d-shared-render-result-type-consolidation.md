# Ticket 8d: Shared render-result type consolidation

## Goal

Make `src/ui/workspace/page_layout/renderer/render_result.rs` the single source of truth for page render results and update the renderer adapters to consume that canonical type everywhere.

## Scope

- Update `src/ui/workspace/page_layout/renderer/page_renderer.rs`.
- Remove the inline `PageRenderResultV1` struct definition from that file.
- Import `super::render_result::PageRenderResultV1` in that file.
- Update `render_page_layout_target(...)` to construct the shared result with `PageRenderResultV1::from_context_and_draw_operations(...)` instead of manually assembling a second result type.
- Keep the recorded draw-operations collection behavior unchanged.
- Update `src/ui/workspace/page_layout/renderer/pdf.rs`.
- Change the PDF adapter entry point so `render_page_result_to_pdf_bytes(...)` accepts `&super::render_result::PageRenderResultV1`.
- Update any helper signatures in `pdf.rs` that still mention the legacy result type from `page_renderer.rs`.
- Update `src/ui/workspace/page_layout/renderer/preview.rs`.
- Change the preview adapter entry point so `render_page_result_to_preview_widget(...)` and the Cairo replay helper accept `&super::render_result::PageRenderResultV1`.
- Update `src/ui/workspace/page_layout/renderer/tests.rs`.
- Remove the alias or import of `super::page_renderer::PageRenderResultV1`.
- Use `super::render_result::PageRenderResultV1` everywhere the tests build or inspect render results.
- Keep the adapter tests exercising the same shared result type that the adapters now accept.
- Update `src/ui/workspace/page_layout/renderer/mod.rs` only if a re-export is needed to keep imports concise.

## Checklist

- [x] Delete the duplicate render-result struct from `page_renderer.rs`.
- [x] Update the shared page renderer to construct `render_result::PageRenderResultV1`.
- [x] Update the PDF adapter to accept the canonical shared result type.
- [x] Update the preview adapter to accept the canonical shared result type.
- [x] Update the renderer tests to stop importing the legacy result type.
- [x] Add or adjust one regression test that proves the adapter entry points accept the canonical shared result type.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Add this test:
  - `render_result_adapter_paths_use_the_canonical_shared_result_type`
- Expected behavior:
  - the test builds a minimal shared result with `PageRenderResultV1::from_context_and_draw_operations`
  - the test passes that same shared result value to the PDF adapter helper and the preview Cairo replay helper
  - the test does not construct or reference the old `page_renderer::PageRenderResultV1` type
  - the adapter helpers compile and run with the canonical shared result type

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
