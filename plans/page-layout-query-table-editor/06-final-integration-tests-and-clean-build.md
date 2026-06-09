# 06 Final Integration Tests and Clean Build

Expected end state: `cargo build` should pass. `cargo test` should pass.

This ticket closes out the query-table editor work, verifies the selection and
inspector flows together, and fixes any compile or test regressions left by the
integration tickets.

## Files To Modify

- Any query-table editor, preview, selection, or layout file that still has a
  failing integration point after tickets `01` through `05`
- `README.md` in this folder if the active task list needs a final check-off

## Exact Changes

- [x] Fix any remaining compile errors caused by the query-table editor
  integration.
- [x] Fix any remaining test failures caused by the query-table editor
  integration.
- [x] Make sure the widget tree, selection model, inspector, preview renderer,
  and PDF export agree on the same query-table column ordering rules.
- [x] Make sure the query-table child selection scope stays attached to its
  parent top-level widget.
- [x] Make sure hidden columns can be restored without disturbing the saved
  stable column order.
- [x] Make sure the right sidebar still reports only the four supported
  selection modes.
- [x] Update the plan README active task list to mark the completed ticket
  files as done.

## Tests To Add

Add any missing regression tests that are needed to keep the whole feature
stable. Prefer tests already named in tickets `01` through `05` before adding
new names.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
