# Ticket 014: Legacy query-table UUID resolution for removed queries

## Goal

Fix UUID-less legacy page-set reconciliation so a removed query cannot be rebound to a different query with the same name during the same edit session.

## Scope

- Keep the legacy UUID fallback support for older page layouts.
- Separate "does this page set reference a removed query?" from "what name should this surviving query table display now?"
- Prefer the historical binding when deciding whether a UUID-less legacy query table should be deleted or reset.
- Do not let a newly created query with the same name steal the legacy binding of a removed query.

## Types and helpers

- Keep `PageSetSummary::query_uuid` and `QueryTableFrameObjectV1::query_uuid`.
- Replace the current one-size-fits-all resolver with explicit helpers such as:
  - `fn resolve_legacy_query_table_uuid(query_table: &QueryTableFrameObjectV1, old_query_uuids_by_name: &HashMap<String, Uuid>) -> Option<Uuid>`
  - `fn resolve_current_query_table_uuid(query_table: &QueryTableFrameObjectV1, current_query_uuids_by_name: &HashMap<String, Uuid>) -> Option<Uuid>`
- Update `page_set_references_only_removed_queries(...)` to resolve UUID-less legacy widgets using the historical/original query map first.
- Update `reset_removed_query_bindings(...)` so it can:
  - clear removed legacy bindings
  - rebind surviving widgets to the current query name only after the removed-query decision has already been made
- Keep the deletion predicate strict:
  - page sets with no query tables are preserved
  - page sets are deleted only when they have at least one query table and every query table resolves to a removed query

## Files likely involved

- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/state/report_layout.rs`
- `src/ui/workspace/page_layout/common/runtime.rs`

## Checklist

- [ ] Split legacy query-table UUID resolution from current rebinding.
- [ ] Make removal detection prefer the historical binding for UUID-less widgets.
- [ ] Keep surviving widgets rebound to the current query name after the deletion decision.
- [ ] Add a regression test for a removed query and a newly added same-name query in the same edit session.
- [ ] Add a regression test that proves UUID-less legacy widgets do not get rebound to the wrong query.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - a removed query is still treated as removed even if a new same-name query is added in the same diff
  - UUID-less legacy query-table widgets keep their original binding for removal detection
  - surviving query-table widgets are rebound to the current query name only after deletion checks

## Verification

- `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`
- `cargo test ui::workspace::page_layout::common::runtime -- --nocapture`

## Commit

- Commit after the ticket passes verification.
