# Ticket 018: Capture an original query snapshot for edit diffs

## Goal

Make the report editor compare edits against a real pre-edit query snapshot so `edited_query_names` reflects actual content changes.

## Scope

- Store the original query objects when the edit dialog opens.
- Stop reconstructing the original query list from the current, already-edited query list.
- Keep the existing `compute_report_editor_query_diff(...)` helper as the diff engine.
- Preserve the current name-based diff payload for milestone 1, but ensure the original side of the comparison is the true before-state.
- Keep the diff payload generation inside the dialog boundary so the app still receives a single `EditReportDraft` with `query_diff`.
- Make sure later query-edit follow-up work can use the same original snapshot to detect newly added fields.

## Types and helpers

- Update `ReportDialogMode::Edit` in `src/ui/new_report_dialog.rs` so it stores the original query snapshot instead of only the names:
  - `original_queries: Vec<ReportQuery>`
- Keep `EditReportDraft` unchanged except for the fact that its `query_diff` should now be built from a real snapshot.
- Update `show_edit_query_dialog_at_tab(...)` to clone the report's current queries into the edit-mode snapshot when the dialog opens.
- Update `accept_dialog_draft(...)` so it passes the stored original snapshot directly into `compute_report_editor_query_diff(...)`.
- Remove the placeholder-query reconstruction logic from `accept_dialog_draft(...)`.
- If a small helper makes the flow clearer, add:
  - `fn original_queries_for_edit_dialog(queries: &[ReportQuery]) -> Vec<ReportQuery>`
- Keep the snapshot helper private to the dialog module.

## Files likely involved

- `src/ui/new_report_dialog.rs`
- `src/app.rs`
- `src/ui/mod.rs`

## Checklist

- [ ] Store a real pre-edit query snapshot when the edit dialog opens.
- [ ] Remove the current placeholder-based original-query reconstruction.
- [ ] Build the diff from the stored snapshot and the edited queries.
- [ ] Keep the milestone 1 diff payload name-based for now.
- [ ] Add doc comments on any new helper(s).
- [ ] Commit the changes after verification.

## Tests

- Add regression coverage that verifies:
  - an in-place SQL edit is reported in `edited_query_names`
  - added and removed queries still appear in the correct diff lists
  - the snapshot is not affected by later dialog mutations

## Verification

- `cargo test ui::new_report_dialog -- --nocapture`
- Add a focused regression test for the edit snapshot behavior.

## Commit

- Commit after the ticket passes verification.
