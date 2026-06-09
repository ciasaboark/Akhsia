# 06 Final Test Matrix and Documentation

Expected end state: `cargo build` should pass. The new tests in this file
should pass.

This ticket is the cleanup pass that forces the page-layout plan to prove the
full feature set end to end and updates the in-repo documentation to match the
new editor/preview model.

## Files To Modify

- `src/ui/workspace/page/mod.rs`
- `src/ui/workspace/page/editor.rs`
- `src/ui/workspace/page/widget_tree.rs`
- `src/ui/workspace/page/selection.rs`
- `src/ui/workspace/page/render_plan.rs`
- `docs/report-file-format.md` only if a page-layout behavior note needs to be
  recorded alongside the persisted layout contract
- `docs/` add a new page-layout editor/preview doc if needed

## Exact Changes

- [x] Add any missing end-to-end unit tests that prove:
  - widget tree ordering is stable
  - multi-selection selection scope is preserved
  - mixed-value inspector fields can be edited directly
  - query table column width changes repaginate horizontally
  - hidden columns stay hidden through the render plan
  - preview page order matches PDF page order
- [x] Add or update documentation for the page-layout editor and preview flow.
- [x] Document that the preview grid is derived from the PDF renderer and not a
  separate rendering system.
- [x] Document that the page-set editor can show continuation pages to the
  right, but not below.
- [x] Document that query table column IDs are stable and are used to preserve
  column styling when labels change.
- [x] Document that mixed-value inspector fields may be typed over to apply the
  new value to every selected widget.
- [x] Do not add any new rendering features in this ticket unless they are
  needed to make the tests pass.

## Tests To Add

Add the following exact test names if they are not already covered by earlier
tickets:

### `query_table_hidden_columns_do_not_appear_in_the_render_plan`

- [x] Build a query table with one hidden column and two visible columns.
- [x] Derive the render plan.
- [x] Assert the hidden column does not appear in any rendered page slice.

### `query_table_column_resizing_moves_later_columns_to_the_right_when_needed`

- [x] Build a query table with three visible columns.
- [x] Expand the first column width.
- [x] Derive the render plan again.
- [x] Assert the later columns move to the next page slice once the current
  page no longer has room.

### `page_preview_and_pdf_rendering_share_one_page_order_contract`

- [x] Create one page layout with more than one physical page.
- [x] Derive the render plan.
- [x] Pass the same plan through the preview and PDF render entry points.
- [x] Assert the resulting page order is identical.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
