# 09 - Query Table Editor Body Preview

## Goal
Update the editor-side query-table preview so body cells use Pango layout and hard clipping while keeping the existing visible-row and continuation-page behavior intact.

## Files to Modify

- Update `src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs`

## Implementation

Change the body-cell rendering path in `draw_query_table_widget(...)` so it:

- builds a `PangoLayout` for each visible body cell using the shared helper from `src/ui/workspace/page_layout/common/text_layout.rs`
- clips each body cell before drawing the text
- aligns the cell text within the measured cell width
- keeps the existing visible-row slicing, footer row, and continuation-page behavior unchanged
- if this ticket chooses to paint a Pango layout directly, use the `pangocairo` crate's `show_layout()` API on the existing Cairo context; do not use `pango::cairo`

Add one private helper in `mod.rs`:

- `fn query_table_cell_layout_spec(...) -> PangoTextLayoutSpec<'_>`

That helper should:

- take the measured column width
- preserve the stored alignment and style settings
- set `wrap` to `false`
- set `ellipsize` to `gtk::pango::EllipsizeMode::End`

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs`:

- `query_table_cell_layout_spec_clips_to_the_cell_bounds`
- `query_table_body_rows_keep_no_result_placeholder_behavior`

The tests should verify:

- a long body value stays inside the cell bounds
- the body-cell helper uses the measured width instead of the text length
- empty query results still produce the same no-result placeholder behavior as today

## Verification

Run:

- `cargo test ui::workspace::page_layout::editor::widgets::query_table -- --nocapture`
- `cargo build`

## Completion Criteria

- Query-table body rows in the editor preview use Pango-based clipping and alignment.
- Existing preview pagination behavior remains unchanged.
