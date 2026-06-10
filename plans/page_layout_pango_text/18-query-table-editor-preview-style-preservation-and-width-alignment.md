# 18 - Query Table Editor Preview Style Preservation And Width Alignment

## Goal
Fix the editor-side query-table preview so the body cells use the same measured widths as the header, and so the helper layout specs preserve the stored per-column styles instead of hard-coding new defaults.

## Files to Modify

- Update `src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs`

## Implementation

Make the query-table preview path respect the saved table model:

- use the measured `column_widths` for both header and body cells
- stop falling back to the raw `column.width` when drawing the body rows
- preserve each column's stored header style when building the header layout spec
- preserve each column's stored body style when building the cell layout spec
- keep the existing pagination, clipping, footer label, and continuation-page behavior unchanged

Do not introduce new measurement logic that bypasses `query_table_column_widths(...)`.

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs`:

- `query_table_body_cells_use_the_measured_column_widths`
- `query_table_layout_specs_preserve_saved_header_and_body_styles`

The tests should verify:

- body cells draw against the same measured widths as the header row
- the helper layout specs keep the model's saved styles instead of replacing them with hard-coded defaults

## Verification

Run:

- `cargo test ui::workspace::page_layout::editor::widgets::query_table -- --nocapture`
- `cargo build`

## Completion Criteria

- Query-table headers and body rows stay aligned on the same measured widths.
- The preview honors the stored column styles from the report layout model.
- The focused query-table preview tests pass.
