# Ticket 008: Query UUID-based reconciliation

## Goal

Switch the editor/app reconciliation path from query names to persisted query UUIDs so renames stay attached to the same query identity.

## Scope

- Replace the name-based query diff payload with a UUID-based payload.
- Keep the editor responsible only for reporting which queries were added, removed, or edited.
- Preserve the existing "no field-level diff yet" rule.
- Use the UUIDs that are already stored on `ReportQuery` to match original and current queries.
- Treat a rename as an edit, not a delete-plus-add.
- Keep the main-window reconciliation path unchanged except for the identity it consumes.

## Types and helpers

- Replace `ReportEditorQueryDiffV1` with a UUID-based payload type, or add a new `ReportEditorQueryDiffV2` if the existing type needs to remain as a compatibility bridge:
  - `added_query_uuids: Vec<Uuid>`
  - `removed_query_uuids: Vec<Uuid>`
  - `edited_query_uuids: Vec<Uuid>`
- Update `EditReportDraft` so `query_diff` carries the UUID-based payload.
- Add a helper that computes the delta from full query snapshots using UUIDs:
  - `fn compute_report_editor_query_diff_by_uuid(original: &[ReportQuery], current: &[ReportQuery]) -> ReportEditorQueryDiffV2`
- Keep the helper inside `src/ui/new_report_dialog.rs` or a sibling module that already owns the dialog snapshot logic.
- Update `accept_dialog_draft(...)` so it produces the UUID-based diff from the original and current query lists before returning control to the app.
- Update `AppModel::reconcile_page_sets_for_query_changes(...)` and `reconcile_query_page_sets(...)` to use the UUID diff when creating and deleting page sets.
- Keep the existing query-name display fields available only for UI text, not for identity matching.

## Behavioral rules

- A query with the same UUID in both snapshots is the same query even if the name or SQL text changed.
- A query present only in the current snapshot is added.
- A query present only in the original snapshot is removed.
- A query present in both snapshots but with changed contents is edited.
- Page-set creation and deletion should key off UUIDs only after this ticket lands.

## Files likely involved

- `src/ui/new_report_dialog.rs`
- `src/app.rs`
- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/state/report_definition.rs`
- `src/ui/workspace/mod.rs`

## Checklist

- [ ] Add the UUID-based diff payload type.
- [ ] Change the dialog accept path to compute UUID-based diffs.
- [ ] Change app-side reconciliation to consume UUIDs.
- [ ] Keep rename behavior as edit-only.
- [ ] Add doc comments on the new payload type and helper.
- [ ] Commit the changes after verification.

## Tests

- Add regression tests that verify:
  - renaming a query keeps the same UUID and reports as an edit
  - adding and removing queries is tracked by UUID
  - reconciliation still creates and deletes the same page sets when UUIDs are used
  - the editor payload remains unchanged when the user cancels

## Verification

- `cargo test ui::new_report_dialog -- --nocapture`
- `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`
- `cargo test app:: -- --nocapture`

## Commit

- Commit after the ticket passes verification.
