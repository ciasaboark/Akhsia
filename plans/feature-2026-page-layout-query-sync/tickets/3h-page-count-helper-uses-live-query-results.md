# Page-count helper uses live query results

## Security finding

Not a security issue. This is a blocking correctness follow-up from the plan review.

## Impact

The reusable page-count helper currently recomputes layout size without the live `QueryResult` rows, so query-table-driven page counts do not update when a query reruns or when the table content changes.

## Required changes

- [ ] Update the reusable page-count helper to accept the live query result or result rows for the page set being recomputed.
- [ ] Thread the live result data through the page-set recomputation path so query-table pagination reflects the current rows.
- [ ] Add regression coverage for a query rerun that increases the page count and one that leaves the page count unchanged.

## Files likely involved

- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/ui/workspace/page_layout/editor/page_sets/browser.rs`
- `src/ui/workspace/page_layout/editor/page_sets/page_set_editor.rs`
- `src/ui/workspace/page_layout/renderer/render_plan.rs`
- `src/ui/workspace/page_layout/common/query_table.rs`
- `src/ui/workspace/page_layout/common/runtime.rs`

## Verification

- [ ] Run `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`
- [ ] Run `cargo test ui::workspace::page_layout::editor::page_sets -- --nocapture`
- [ ] Run `cargo test`
- [ ] Confirm a page-set edit or query rerun now updates the cached page count when query-table rows change

## Review notes

The current helper path passes `None` for query results, which prevents live query-table pagination from affecting the cached page count. This ticket captures the missing wiring required to make the recalculation helper actually reflect runtime data.
