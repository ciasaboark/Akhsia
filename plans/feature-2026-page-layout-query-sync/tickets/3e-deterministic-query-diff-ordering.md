# Ticket 013: Deterministic UUID diff ordering

## Goal

Make the UUID-based query diff preserve the report's query order so page-set creation and reconciliation stay deterministic when multiple queries are added, removed, or edited in one Apply Changes pass.

## Scope

- Keep the UUID-based diff payload.
- Stop collecting diff UUIDs by iterating `HashMap::keys()` / `HashMap::iter()`.
- Preserve the original/current query slice order when building `added_query_uuids`, `removed_query_uuids`, and `edited_query_uuids`.
- Keep the diff payload stable for both the app reconciliation path and any later query-change consumers.

## Types and helpers

- Keep `ReportEditorQueryDiffV2` as the payload type.
- Update `compute_report_editor_query_diff_by_uuid(original: &[ReportQuery], current: &[ReportQuery]) -> ReportEditorQueryDiffV2` so it walks the slices in a deterministic order.
- Add a private helper such as:
  - `fn query_uuid_order(queries: &[ReportQuery]) -> Vec<uuid::Uuid>`
  - or `fn ordered_query_uuids_by_presence(original: &[ReportQuery], current: &[ReportQuery]) -> (...)`
- Prefer an implementation that:
  - collects added UUIDs in the order they appear in `current`
  - collects removed UUIDs in the order they appear in `original`
  - collects edited UUIDs in the order they appear in `current`
- Avoid sorting by UUID text unless there is no better deterministic source order, because source order should match the user's report ordering.

## Files likely involved

- `src/ui/new_report_dialog.rs`
- `src/app.rs`
- `src/ui/workspace/page_layout/common/layout_adapter.rs`

## Checklist

- [ ] Update the UUID diff helper to preserve slice order.
- [ ] Keep the payload shape unchanged.
- [ ] Add doc comments on any new helper(s).
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - adding multiple queries returns UUIDs in report order
  - removing multiple queries returns UUIDs in report order
  - edited UUIDs stay in report order
  - mixed add/remove/edit changes produce a deterministic payload across repeated runs

## Verification

- `cargo test ui::new_report_dialog -- --nocapture`
- `cargo test app:: -- --nocapture`
- `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`

## Commit

- Commit after the ticket passes verification.
