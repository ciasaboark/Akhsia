# 15 - Query Table Preview Measurement And Alignment Fix

## Goal
Fix the editor-side query-table preview so header and body cells use the same measured widths and the width callback measures actual glyph width instead of layout height.

## Files to Modify

- Update `src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs`
- Update `src/ui/workspace/page_layout/common/query_table.rs` if the width helper needs a small adjustment to support the preview fix cleanly

## Implementation

Make the query-table preview path consistent with the shared Pango measurement helpers:

- change the preview measurement callback to return the layout's measured width, not its height
- keep the measured header widths and body cell widths in the same per-page slice so the table stays aligned
- continue clipping header and body cell text to each cell bounds
- keep the existing pagination, footer label, and continuation-page behavior unchanged

Do not introduce new measurement logic that bypasses `query_table_column_widths(...)`.

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs`:

- `query_table_preview_measurement_uses_layout_pixel_width`
- `query_table_header_and_body_cells_share_the_same_measured_widths`

The tests should verify:

- the preview measurement callback uses the layout's measured width, not its height
- header and body cells draw against the same measured width values so the table stays aligned

## Verification

Run:

- `cargo test ui::workspace::page_layout::editor::widgets::query_table -- --nocapture`
- `cargo build`

## Completion Criteria

- The query-table preview measures widths from Pango glyph metrics.
- Header and body cells stay aligned on the same measured widths.
- The focused query-table preview tests pass.
