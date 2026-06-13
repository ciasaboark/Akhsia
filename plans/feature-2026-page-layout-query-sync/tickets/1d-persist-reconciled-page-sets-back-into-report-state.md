# Ticket 016: Persist reconciled page sets back into report state

## Goal

Make the app-side query reconciliation actually update the loaded report's saved page-layout model instead of only mutating a temporary page-set list and logging the result.

## Scope

- Update the reconciliation flow in `src/app.rs` so the reconciled page sets are written back into `report.report.page_layout`.
- Preserve the existing `PageLayoutV1` shape when no reconciliation changes are needed.
- Keep the page-set order returned by reconciliation as the saved order in the report model.
- Make sure removed page sets stay removed after Apply Changes instead of only disappearing from the temporary reconciliation vector.
- Make sure query-table bindings cleared during reconciliation stay cleared in the persisted page layout.
- Refresh any shell or browser state that depends on the page layout after the report model is updated.
- Keep the reconciliation work on the Apply Changes path only.

## Types and helpers

- Add or update a helper in `src/app.rs` that takes the reconciled page sets and writes them back into the loaded report:
  - `fn persist_reconciled_page_sets(&mut self, report_id: u64, page_sets: Vec<PageSetSummary>)`
- Add a helper that converts a reconciled page-set list back into a concrete `PageLayoutV1`:
  - `fn page_layout_from_page_sets(page_sets: &[PageSetSummary], previous_layout: Option<&PageLayoutV1>) -> PageLayoutV1`
- The layout reconstruction helper should:
  - carry forward the existing `layout_version`
  - reuse the existing `PageSetupV1`
  - emit `page_definitions` in the same order as the reconciled page sets
  - rebuild `objects` from the reconciled page-set summaries
- If the report already has a page layout, keep any page-layout-only metadata that is not represented by `PageSetSummary` if the model grows additional fields later.
- Keep the persistence helper private to `src/app.rs`; the conversion helper can live in the shared layout adapter if that makes the round trip easier to test.

## Files likely involved

- `src/app.rs`
- `src/state/report_layout.rs`
- `src/ui/workspace/page_layout/common/layout_adapter.rs`

## Checklist

- [ ] Write the reconciled page sets back into `report.report.page_layout`.
- [ ] Preserve the existing layout version and page setup during the round trip.
- [ ] Keep the reconciled page order in the saved report model.
- [ ] Refresh shell or browser state after the model update.
- [ ] Add doc comments on the new persistence helper(s).
- [ ] Commit the changes after verification.

## Tests

- Add regression coverage that verifies:
  - Apply Changes updates the saved page layout, not just a temporary vector
  - removed query-owned page sets stay removed after the report is saved
  - query-table bindings cleared during reconciliation remain cleared in the persisted model
  - the report keeps its page order after a reconciliation pass

## Verification

- `cargo test app:: -- --nocapture`
- Add a focused regression test for the persistence round trip.

## Commit

- Commit after the ticket passes verification.
