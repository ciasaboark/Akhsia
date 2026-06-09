# 08 - Query Table Editor Header Preview

## Goal
Update the editor-side query-table preview so header cells are laid out with Pango and clipped to each cell bounds.

## Files to Modify

- Update `src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs`

## Implementation

Change the header rendering path in `draw_query_table_widget(...)` so it:

- uses `query_table_column_widths(...)` from `src/ui/workspace/page_layout/common/query_table.rs`
- builds a `PangoLayout` for each header cell using the shared helper from `src/ui/workspace/page_layout/common/text_layout.rs`
- clips each header cell before drawing the text
- keeps the existing header height, visible-column ordering, and continuation-page behavior unchanged
- if this ticket chooses to paint a Pango layout directly, use the `pangocairo` crate's `show_layout()` API on the existing Cairo context; do not use `pango::cairo`

Add one private helper in `mod.rs`:

- `fn query_table_header_layout_spec(...) -> PangoTextLayoutSpec<'_>`

That helper should:

- take the measured column width
- preserve the table font family, size, bold, italic, underline, and alignment settings
- set `wrap` to `false`
- set `ellipsize` to `gtk::pango::EllipsizeMode::End`

Do not change body-row rendering in this ticket.

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs`:

- `query_table_header_layout_spec_uses_the_measured_column_width`
- `query_table_header_layout_spec_preserves_alignment_and_style_flags`

The tests should verify:

- the header layout uses the measured column width, not the raw character count
- the helper keeps the stored alignment and style flags

## Verification

Run:

- `cargo test ui::workspace::page_layout::editor::widgets::query_table -- --nocapture`
- `cargo build`

## Completion Criteria

- Query-table headers in the editor preview use Pango-based measurement and clipping.
- The body rows still behave exactly as before.
