# Ticket 022: Preview adapter boundary

## Goal

Add the thin preview adapter that converts shared render results into preview imagery without making layout decisions.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/preview.rs`.
- Add a preview adapter type or helper named `PreviewRenderAdapterV1` or `render_page_result_to_preview_widget`.
- Make the adapter accept the shared render result from the orchestration layer.
- Make the adapter turn abstract draw operations into Cairo drawing or PDF-backed rasterization consistently.
- Keep widget ordering, continuation selection, and page labeling out of the adapter.
- Keep preview-specific primitives isolated to this file and any preview-only helper types it needs.

## Checklist

- [ ] Add the preview adapter entry point or adapter type.
- [ ] Convert shared draw operations into preview output.
- [ ] Keep layout decisions out of the adapter.
- [ ] Keep preview-only primitives isolated.
- [ ] Add doc comments on the adapter entry point and helpers.
- [ ] Add unit tests for preview conversion behavior.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/preview.rs`
- Add these tests:
  - `preview_adapter_consumes_shared_render_results_without_redeciding_layout`
  - `preview_adapter_emits_preview_output_for_abstract_draw_operations`
  - `preview_adapter_keeps_backend_specific_primitives_out_of_the_shared_layer`
- Expected behavior:
  - the adapter reads the shared render result and emits preview imagery for that result
  - the adapter converts abstract draw operations into preview output consistently
  - the shared layer remains free of Cairo and texture-specific types

## Verification

- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`

## Commit

- Commit after the ticket passes verification.
