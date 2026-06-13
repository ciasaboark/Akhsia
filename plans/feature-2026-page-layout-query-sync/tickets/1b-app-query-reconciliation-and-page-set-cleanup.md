# Ticket 002: App-side query reconciliation and page-set cleanup

## Goal

Use the query diff payload in the main window to create page sets for newly added queries and remove query-owned page sets for deleted queries.

## Scope

- Update `src/app.rs` so `AppInput::EditReportQuery` accepts the query diff from the editor.
- Run reconciliation only after the user applies changes in the report editor.
- Ignore edits for now, but keep the edited-name list flowing through the app boundary for later use.
- Create a default page set for each newly added query name by reusing the current default page-layout builder.
- Walk existing page sets and inspect each `PageObjectKindV1::QueryTable` binding.
- Delete a page set only when every query-table widget in that page set is bound to a removed query name.
- Keep a page set if at least one query-table widget still points at a surviving query.
- Reset any query-table widget that referenced a removed query by clearing `QueryTableFrameObjectV1.query_name`, but leave the rest of the page set intact.
- Leave non-query-table page objects untouched.

## Types and helpers

- Add `QueryPageSetReconciliationResultV1` with these fields:
  - `created_page_set_names: Vec<String>`
  - `removed_page_set_names: Vec<String>`
  - `reset_query_table_count: usize`
- Add `fn reconcile_query_page_sets(page_sets: &mut Vec<PageSetSummary>, report_queries: &[ReportQuery], diff: &ReportEditorQueryDiffV1, assets: &ReportAssetsV1, attachments: &ReportAttachmentsV1, report_file_path: Option<&Path>) -> QueryPageSetReconciliationResultV1`.
- Add `fn page_set_references_only_removed_queries(page_set: &PageSetSummary, removed_query_names: &HashSet<String>) -> bool`.
- Add `fn reset_removed_query_bindings(page_set: &mut PageSetSummary, removed_query_names: &HashSet<String>) -> usize`.
- For new queries, build the page set by calling the existing generated page-set helper with the single query name and then appending the returned page set to the browser list.
- For new queries, call `generated_page_sets_for_queries(&[query_name], &[None], &report.assets, &report.attachments, report_file_path.as_deref())` as the bridge until the shared default-page helper from milestone 2 exists.
- For removed queries, use the scan/reset helper to decide whether to delete the page set or clear only the removed bindings.
- Keep the reconciliation helper deterministic by processing added names in the order they appear in the diff payload and processing page sets in their current order.
- Make `src/app.rs` call the reconciliation helper immediately after `report.report.queries` is updated and before the shell state is synced, so the browser list reflects the new structure on the next refresh.

## Files likely involved

- `src/app.rs`
- `src/state/default_page_report.rs`
- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/ui/workspace/page_layout/common/query_table_matching.rs`
- `src/state/report_layout.rs`

## Checklist

- [ ] Add the app-side reconciliation entry point.
- [ ] Add the page-set scan/reset helper(s) needed for removed query-table bindings.
- [ ] Create default page sets for newly added queries.
- [ ] Delete fully orphaned page sets.
- [ ] Keep partially affected page sets and reset only the removed bindings.
- [ ] Add doc comments on the new helpers.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - reconciliation runs only after successful Apply Changes
  - added queries create page sets
  - removed queries delete only fully orphaned page sets
  - page sets survive when at least one query-table widget still references a surviving query
  - query-table widgets that pointed at removed queries are reset
  - the existing non-query page objects remain untouched

## Verification

- `cargo test app:: -- --nocapture`
- Add focused regression tests for page-set cleanup and diff handling.

## Commit

- Commit after the ticket passes verification.
