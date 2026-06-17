# Ticket 001: Report editor query diff payload and apply flow

## Goal

Capture the query delta when the user clicks Apply Changes in the report editor, and carry that delta back to the main window without doing field-level diffing yet.

## Scope

- Add a small query diff payload type under `src/ui/new_report_dialog.rs` or a nearby report-editor helper module.
- Capture the original query-name snapshot when the edit dialog opens and keep it with the dialog state.
- Compare the original and final query-name lists only when the user clicks Apply Changes.
- Include `added_query_names`, `removed_query_names`, and `edited_query_names` in the payload.
- Thread the payload through `EditReportDraft` so `AppInput::EditReportQuery` can carry it back to `src/app.rs`.
- Treat the report's existing unique query name as the query identifier for this milestone.
- Do not emit the payload on Cancel, Escape, or window-close discard paths.
- Keep field-level edit comparison out of this ticket so a later module can decide whether an edited query actually changed in a way that matters to page-set reconciliation.
- Keep the diff logic local to the report editor instead of teaching the main window how to reconstruct the original query snapshot.

## Types and helpers

- Add `ReportEditorQueryDiffV1` with these fields:
  - `added_query_names: Vec<String>`
  - `removed_query_names: Vec<String>`
  - `edited_query_names: Vec<String>`
- Derive `Clone`, `Debug`, `Default`, `PartialEq`, and `Eq` for the diff payload so the dialog can snapshot and compare it in tests.
- Add `fn compute_report_editor_query_diff(original: &[ReportQuery], current: &[ReportQuery]) -> ReportEditorQueryDiffV1`.
- Make `compute_report_editor_query_diff` compare queries by name:
  - names present only in `current` go into `added_query_names`
  - names present only in `original` go into `removed_query_names`
  - names present in both but with a different `ReportQuery` value go into `edited_query_names`
- Add a `query_diff: ReportEditorQueryDiffV1` field to `EditReportDraft` so the payload travels through the existing `Rc<dyn Fn(EditReportDraft)>` callback.
- Keep the diff helper pure so it can be unit tested without GTK state.

## Files likely involved

- `src/ui/new_report_dialog.rs`
- `src/ui/report_editor/query_tab.rs`
- `src/app.rs`

## Checklist

- [ ] Add the query diff payload type.
- [ ] Capture the initial query identifier snapshot when the dialog opens.
- [ ] Compute the delta on Apply Changes only.
- [ ] Thread the diff payload through the edit callback path.
- [ ] Add doc comments on the new type and helper(s).
- [ ] Commit the changes after verification.

## Tests

- Add tests near the editor code that verify:
  - Apply Changes emits the expected added/removed/edited identifiers.
  - Cancel and discard paths do not emit a diff payload.
  - Edited-only changes do not report add/remove entries.
  - the payload rides through `EditReportDraft` without changing the existing query-editor validation flow.

## Verification

- `cargo test ui::new_report_dialog -- --nocapture`

## Commit

- Commit after the ticket passes verification.
