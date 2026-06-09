# Akh Page Layout Query Table Editor Plan

This folder contains the active implementation plan for query table widgets in
the page-layout editor and preview stack.

The plan covers:

- stable query-table column identity
- query-table column reconciliation when the report result set changes
- widget-tree child rows for query table headers and columns
- top-level and child-component selection behavior
- nested inspector modes for query table widgets
- query-table preview and PDF pagination behavior

Process the active files below in alphanumeric order. Implement exactly one
plan file at a time. Each plan file is written for a less-capable local agent:
follow the named files, symbols, method names, test names, and assertions
literally.

Rules for every plan file:

- Do not add a third-party dependency unless a human explicitly approves it.
- Do not combine multiple plan files into one change.
- Do not rename public or serialized fields unless that plan file explicitly
  instructs you to do so.
- If the plan says to add a test, use the exact test name from the plan.
- Add or update type/function header comments for every new type and function.
- After implementing the file, mark each checklist item in that plan file as
  done.
- If a ticket says `cargo build` and `cargo test` should pass, run both before
  finishing that ticket.
- If a ticket says the tree may be temporarily non-compilable, do not expect a
  clean build from that ticket.
- If the source plan and a ticket disagree, follow the ticket.

Milestones:

- Tickets `01` through `03` are compile-safe checkpoints and should end with a
  clean `cargo build` and `cargo test`.
- Tickets `04` and `05` are integration tickets and may temporarily leave the
  tree in a non-compilable state; do not expect a clean build from those
  tickets unless the ticket itself says otherwise.
- Ticket `06` is the final cleanup and verification milestone and should end
  with a clean `cargo build` and `cargo test`.

Active task list:

- [x] `01-query-table-column-identity-and-runtime-metadata.md`
- [x] `02-query-table-column-reconciliation-and-runtime-append.md`
- [x] `03-query-table-tree-children-and-selection-scopes.md`
- [x] `04-query-table-inspector-modes-and-child-styling.md`
- [x] `05-query-table-preview-and-pdf-pagination.md`
- [x] `06-final-integration-tests-and-clean-build.md`

Required order:

1. `01-query-table-column-identity-and-runtime-metadata.md`
2. `02-query-table-column-reconciliation-and-runtime-append.md`
3. `03-query-table-tree-children-and-selection-scopes.md`
4. `04-query-table-inspector-modes-and-child-styling.md`
5. `05-query-table-preview-and-pdf-pagination.md`
6. `06-final-integration-tests-and-clean-build.md`

Notes:

- Query-table styling is stored inside each query-table widget instance, not in
  shared report-level query metadata.
- Stable column identity is runtime-derived and persisted on the widget’s saved
  column entries.
- Stable columns must render first, in the order recorded by the widget.
- Any new or unmatched columns must be appended to the far right in SQL result
  order.
- Child-component selection is scoped to the selected top-level query-table
  widget. Do not flatten child selections across multiple top-level widgets.
- The right sidebar should support exactly four modes:
  1. one selected top-level widget
  2. multiple selected top-level widgets
  3. one selected child component
  4. multiple selected child components
