# Ticket 019: Preserve static page sets during query removal

## Goal

Keep page sets that do not contain any query-table widgets when the user removes a query, so static content-only page sets are not deleted accidentally during reconciliation.

## Scope

- Update the query-removal predicate in `src/ui/workspace/page_layout/common/layout_adapter.rs` so it only deletes page sets that actually contain query-table widgets.
- Treat page sets with zero query-table widgets as static page sets that should survive query removal.
- Keep the existing behavior for page sets that do contain query-table widgets and reference only removed queries.
- Leave the removed-query reset behavior unchanged for surviving page sets that still contain query tables.

## Types and helpers

- Update `fn page_set_references_only_removed_queries(page_set: &PageSetSummary, removed_query_names: &HashSet<String>) -> bool` so it returns `true` only when:
  - the page set contains at least one `QueryTable` widget, and
  - every `QueryTable` widget in the page set references a removed query name
- If a small helper makes the condition clearer, add:
  - `fn page_set_has_query_tables(page_set: &PageSetSummary) -> bool`
- Keep the helper private to the layout adapter module.
- Keep the return type of the existing predicate unchanged so the reconciliation flow does not need a signature update.

## Files likely involved

- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/ui/workspace/page_layout/common/query_table.rs`

## Checklist

- [x] Update the predicate so static page sets are preserved.
- [x] Add a regression test for a page set with no query tables.
- [x] Add doc comments on any new helper(s).
- [x] Commit the changes after verification.

## Tests

- Add regression coverage that verifies:
  - a page set with no query tables survives query removal
  - page sets with query tables still delete when all of those query tables point at removed queries

## Verification

- `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`

## Commit

- Commit after the ticket passes verification.
