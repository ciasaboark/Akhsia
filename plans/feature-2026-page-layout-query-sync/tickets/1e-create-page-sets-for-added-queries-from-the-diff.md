# Ticket 017: Create page sets for added queries from the diff payload

## Goal

Fix the added-query reconciliation path so newly added queries actually produce default page sets during Apply Changes.

## Scope

- Stop filtering the diff's added-query names against the current query list.
- Treat `ReportEditorQueryDiffV1.added_query_names` as the source of truth for new queries.
- Create one default page set for each added query name.
- Keep the created page sets in the same order as the diff payload.
- Keep the removed-query logic unchanged except where it depends on the added-query flow.
- Make sure the reconciliation summary reports the names of the page sets that were actually created.
- Keep this logic inside the shared layout reconciliation path so the app layer does not need a second query-name comparison.

## Types and helpers

- Update `reconcile_query_page_sets(...)` in `src/ui/workspace/page_layout/common/layout_adapter.rs` so it uses:
  - `diff.added_query_names`
  - `diff.removed_query_names`
- Keep the existing return type:
  - `QueryPageSetReconciliationResultV1`
- If you want to make the code easier to read, add a small helper for the new-query branch:
  - `fn append_default_page_sets_for_added_queries(page_sets: &mut Vec<PageSetSummary>, added_query_names: &[String], assets: &ReportAssetsV1, attachments: &ReportAttachmentsV1, report_file_path: Option<&Path>) -> Vec<String>`
- The helper should return the names of the page sets that were actually appended, not the source query names.
- When creating page sets, continue using `generated_page_sets_for_queries(...)` until the shared default page-set synthesis helper from milestone 2 is in place.
- Keep the helper deterministic by preserving the order of `added_query_names`.

## Files likely involved

- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/state/report_layout.rs`
- `src/app.rs`

## Checklist

- [ ] Remove the added-query filter that checks against the current query list.
- [ ] Create one default page set per added query name.
- [ ] Record the actual created page-set names in the reconciliation summary.
- [ ] Keep the removed-query handling unchanged except for any signature adjustments needed by the fix.
- [ ] Add doc comments on any new helper(s).
- [ ] Commit the changes after verification.

## Tests

- Add regression coverage that verifies:
  - a newly added query creates a default page set
  - multiple added queries create multiple page sets in order
  - the reconciliation summary reports the actual created page-set names
  - removed-query cleanup still works when the added-query path runs first

## Verification

- `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`
- Add a focused regression test for the added-query branch.

## Commit

- Commit after the ticket passes verification.
