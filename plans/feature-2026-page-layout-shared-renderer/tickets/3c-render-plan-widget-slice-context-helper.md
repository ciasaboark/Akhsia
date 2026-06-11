# Ticket 013: Render-plan widget slice context helper

## Goal

Add the render-plan helper that turns one derived page and one derived widget into a resolved widget slice context.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/render_plan.rs`.
- Add a helper named `page_render_widget_slice_context_for_widget` that accepts:
  - `&PageRenderPlanV1`
  - `&PageRenderPageV1`
  - `&PageRenderWidgetV1`
- Make the helper return `Result<PageRenderWidgetSliceContextV1, PageRenderError>`.
- For simple widgets, make the helper return a slice context with:
  - `column_slice_index = 0`
  - `column_slice_count = 1`
  - `row_slice_index = 0`
  - `row_slice_count = 1`
- For query-table widgets, make the helper:
  - resolve the query-table row and column slice counts using the helper from ticket 012
  - map the widget page index to the matching column and row slice indexes
  - return an error if the widget page index is outside the derived page range
- Keep the helper backend-neutral and usable by preview, PDF, and any future async page rendering path.

## Checklist

- [ ] Add the widget-slice-context helper to render_plan.rs.
- [ ] Reuse the query-table slice helper from ticket 012.
- [ ] Make simple widgets produce a single-slice context.
- [ ] Make query-table widgets produce column and row slice indexes.
- [ ] Return a render-plan error for out-of-range widget page indexes.
- [ ] Add doc comments on the helper.
- [ ] Add unit tests for simple widgets, query tables, and rejection behavior.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/render_plan.rs`
- Add these tests:
  - `page_render_widget_slice_context_for_widget_uses_single_slices_for_simple_widgets`
  - `page_render_widget_slice_context_for_widget_resolves_query_table_column_and_row_slices`
  - `page_render_widget_slice_context_for_widget_rejects_out_of_range_widget_page_indexes`
- Expected behavior:
  - simple widgets always receive a single-slice context
  - query-table widgets receive the correct column and row slice indexes for the current page index
  - invalid widget page indexes return a render-plan error before any drawing begins

## Verification

- `cargo test ui::workspace::page_layout::renderer::render_plan -- --nocapture`

## Commit

- Commit after the ticket passes verification.
