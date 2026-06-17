# Ticket 009: Default layout fallback for all queries

## Goal

Fix the report-storage fallback path so reports without a concrete page layout synthesize a default page layout for all queries, not just the first one.

## Scope

- Replace the first-query-only fallback in `saved_layout_for_report()` with a query-aware default layout path.
- Keep table-layout reports unchanged.
- Keep the existing saved page-layout path unchanged when `report.page_layout` is already present.
- Preserve query ordering when the fallback layout is synthesized.
- Reuse the shared default page-layout builder instead of duplicating the default page template.
- Keep the fallback behavior inside the storage/import layer, not the editor.

## Types and helpers

- Add a helper in `src/state/default_page_report.rs` or a similarly core module that can build a full default page layout from all queries:
  - `fn build_default_page_layout_for_queries(query_names: &[String]) -> PageLayoutV1`
- The helper should:
  - create one default page definition per query
  - reuse `build_default_page_layout_for_query(...)` for the actual page contents
  - preserve query order exactly as supplied
  - fall back to `ReportDefinition::DEFAULT_QUERY_NAME` when the report has no queries
- Update `saved_layout_for_report(report: &ReportDefinition) -> ReportLayoutV5` so the fallback path calls the new helper with the full query list.
- Keep the helper pure and deterministic so report save/import code can call it without editor state.

## Files likely involved

- `src/state/default_page_report.rs`
- `src/report_storage.rs`
- `src/state/report_definition.rs`

## Checklist

- [ ] Add the full-query default layout helper.
- [ ] Route the storage fallback path through the helper.
- [ ] Preserve the existing table-layout behavior.
- [ ] Add doc comments on the helper and any new support types.
- [ ] Commit the changes after verification.

## Tests

- Add regression tests that verify:
  - a report with multiple queries gets a synthesized default layout for each query
  - a report with one query still works as before
  - table-layout reports are unchanged
  - the synthesized layout preserves query order

## Verification

- `cargo test report_storage -- --nocapture`
- `cargo test state::default_page_report -- --nocapture`

## Commit

- Commit after the ticket passes verification.
