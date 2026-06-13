# Ticket 005: Shared default page-set synthesis helper

## Goal

Add one shared helper that builds the default page set for a query and reuse it for both newly added queries and legacy report upgrade paths.

## Scope

- Add a shared helper for synthesizing a default page set from one query.
- Prefer a helper that returns a `PageSetSummary` or equivalent browser-ready page-set record, not just a raw `PageLayoutV1`.
- Accept both the query name and the persisted query UUID so the helper can survive the milestone 2 identity migration.
- Use the same helper when the main window creates page sets for newly added queries.
- Use the same helper when report upgrade code needs to backfill missing default page sets.
- Keep the helper flexible enough that a future user-designed template can replace the hard-coded defaults without changing the call sites.
- Keep the default page-set structure consistent with the current title/date/divider/query-table pattern.
- Reuse the existing default page-layout builder for the actual page contents so this ticket does not invent a second template.

## Types and helpers

- Add `DefaultQueryPageSetSpecV1` with these fields:
  - `query_name: String`
  - `query_uuid: Uuid`
  - `query_result: Option<QueryResult>`
  - `page_set_index: usize`
  - `report_file_path: Option<PathBuf>`
- Add `fn build_default_page_set_for_query(spec: &DefaultQueryPageSetSpecV1, assets: &ReportAssetsV1, attachments: &ReportAttachmentsV1) -> PageSetSummary`.
- Extend `PageSetSummary` with a `query_uuid: Uuid` field so the browser and invalidation code can keep using the same identity after milestone 2 lands.
- Make the helper create exactly one browser-ready page set using the existing default page-layout builder, then fill `PageSetSummary` with:
  - the generated page ID/name
  - the bound query name
  - the bound query UUID
  - the live query result data if present
  - the computed page count from the shared render plan
- Keep the helper pure with respect to editor state so it can be called from `src/app.rs`, `src/report_storage.rs`, and future migration code.
- Reuse `generated_page_sets_for_queries` only as a temporary bridge if necessary, but make `build_default_page_set_for_query` the shared API for this milestone.

## Files likely involved

- `src/state/default_page_report.rs`
- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/report_storage.rs`

## Checklist

- [ ] Add the shared synthesis helper.
- [ ] Route new-query page-set creation through the helper.
- [ ] Route upgrade-path default page-set creation through the helper.
- [ ] Add doc comments on the helper and any new support types.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - the helper builds the expected default page-set structure
  - new-query creation and upgrade-path synthesis produce the same result
  - empty or missing query metadata still yields a usable default page set
  - the helper does not require editor-specific state to run

## Verification

- `cargo test state::default_page_report -- --nocapture`
- `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`

## Commit

- Commit after the ticket passes verification.
