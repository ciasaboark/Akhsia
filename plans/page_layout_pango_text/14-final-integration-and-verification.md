# 14 - Final Integration And Verification

## Goal
Review the full Pango text-layout refactor, remove any dead helper code, and verify the preview and PDF paths still pass their focused tests as a whole.

## Files to Review

- `src/ui/workspace/page_layout/common/text_layout.rs`
- `src/ui/workspace/page_layout/common/query_table.rs`
- `src/ui/workspace/page_layout/common/watermark.rs`
- `src/ui/workspace/page_layout/editor/canvas.rs`
- `src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs`
- `src/ui/workspace/page_layout/renderer/preview.rs`
- `src/ui/workspace/page_layout/renderer/pdf.rs`

## Implementation

Do a final cleanup pass only if needed:

- remove dead Cairo `text_extents()` helpers that are no longer called
- remove any duplicate alignment helpers that the shared Pango path replaced
- remove any accidental `pango::cairo` references; the only permitted bridge is the `pangocairo` crate
- keep the shared helper layer as the single source of truth for measurement and alignment

Do not introduce new behavior in this ticket unless a cleanup requires it.

## Tests to Run

Run the focused tests from the earlier tickets first:

- `cargo test ui::workspace::page_layout::common::text_layout -- --nocapture`
- `cargo test ui::workspace::page_layout::common::query_table -- --nocapture`
- `cargo test ui::workspace::page_layout::common::watermark -- --nocapture`
- `cargo test ui::workspace::page_layout::editor::canvas -- --nocapture`
- `cargo test ui::workspace::page_layout::editor::widgets::query_table -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::pdf -- --nocapture`

Then run the full verification:

- `cargo build`
- `cargo test`

## Completion Criteria

- The shared Pango text path is the only active measurement/alignment implementation.
- The focused tests pass.
- The full build and full test suite pass.
