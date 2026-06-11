# Ticket 021: PDF adapter boundary

## Goal

Add the thin PDF adapter that converts one shared page render result, including its recorded draw operations, into PDF output without making layout decisions.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/pdf.rs`.
- Add one PDF adapter entry point named `render_page_result_to_pdf_bytes`.
- Make the adapter accept `&PageRenderResultV1` from the orchestration layer.
- Make the adapter turn `PageRenderResultV1.draw_operations` into PDF content streams and resources in the order they were recorded.
- Keep widget ordering, continuation selection, and page labeling out of the adapter.
- Keep PDF-specific primitives isolated to this file and any PDF-only helper types it needs.

## Checklist

- [ ] Add the PDF adapter entry point or adapter type.
- [ ] Convert shared draw operations into PDF output.
- [ ] Keep layout decisions out of the adapter.
- [ ] Keep PDF-only primitives isolated.
- [ ] Add doc comments on the adapter entry point and helpers.
- [ ] Add unit tests for PDF conversion behavior.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/pdf.rs`
- Add these tests:
  - `pdf_adapter_consumes_shared_render_result_draw_operations_in_order`
  - `pdf_adapter_emits_pdf_content_for_abstract_draw_operations`
  - `pdf_adapter_keeps_backend_specific_primitives_out_of_the_shared_layer`
- Expected behavior:
  - the adapter reads the shared render result and emits PDF output for that result
  - the adapter converts abstract draw operations into PDF content streams and resources
  - the shared layer remains free of PDF-only types

## Verification

- `cargo test ui::workspace::page_layout::renderer::pdf -- --nocapture`

## Commit

- Commit after the ticket passes verification.
