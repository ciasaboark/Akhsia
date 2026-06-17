# Ticket 003: Query reconciliation regression tests

## Goal

Lock in the apply-only reconciliation behavior and the page-set deletion/reset rules with regression coverage.

## Scope

- Add end-to-end style tests for the report editor apply path and the shell reconciliation path.
- Cover the cancel and window-close discard flows so they do not mutate page sets.
- Cover the add-only case, remove-only case, and mixed add/remove case.
- Cover the edited-only case so it is a no-op for this milestone.
- Cover the orphaned-page-set rule and the keep-page-set rule when at least one query-table widget still points at a surviving query.
- Keep the tests focused on the current milestone behavior, not on the future field-diff module.

## Test shape

- Add one dialog-level test that exercises the `show_edit_query_dialog_at_tab(...)` Apply callback and verifies it produces a populated `EditReportDraft.query_diff`.
- Add one app-level test that feeds `AppInput::EditReportQuery` into `App::update` and verifies the reconciliation result on the page-set browser state.
- Add one cleanup test that starts with at least one page set containing two query-table widgets so the implementation can prove the “delete only when all widgets are orphaned” rule.
- Add one edited-only test that proves the diff payload can carry edited names without creating or removing page sets.

## Files likely involved

- `src/ui/new_report_dialog.rs`
- `src/app.rs`
- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/ui/workspace/page_layout/common/query_table_matching.rs`

## Checklist

- [ ] Add apply-vs-cancel tests for the report editor diff payload.
- [ ] Add create-on-add regression coverage.
- [ ] Add delete-on-full-orphan regression coverage.
- [ ] Add retain-on-partial-or-surviving-query regression coverage.
- [ ] Add edited-only no-op coverage.
- [ ] Commit the changes after verification.

## Tests

- Add tests in the smallest useful module boundaries available, with comments that explain why each case matters.
- Prefer assertions that inspect the returned diff payload and the resulting page-set/query-table state instead of only checking that no panic occurred.

## Verification

- `cargo test -- --nocapture`
- Run the targeted editor and app tests added by the earlier milestone tickets.

## Commit

- Commit after the ticket passes verification.
