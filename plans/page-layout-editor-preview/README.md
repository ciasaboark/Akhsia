# Akh Page Layout Editor and Preview Plan

This folder contains the active implementation plan for the next page-layout
work after the file-format and default-layout tasks.

This plan is about the editor and preview experience:

- PDF-first rendering with `pdf-writer` for export and `pdfium-render`
  for preview rasterization
- a rendered page grid as the default view
- a page-set editor with left-side widget tree navigation
- selection-aware inspector controls
- query-table pagination across horizontal continuation pages

The remaining undecided items are tracked in
[`OPEN-DECISIONS.md`](./OPEN-DECISIONS.md). Do not start implementation until
those decisions are resolved.

Older drafts do not live here. Do not implement files from other plan folders
unless a human explicitly asks for one of those files.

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
- Run `cargo build`.
- Run `cargo test`.
- Treat build or test failures as warnings unless the plan file explicitly
  says the task is expected to fail. Include the failing command and the first
  useful compiler/test error in your final response.

This plan assumes the page-layout file-format work has already landed. The
editor and preview plan should not change the binary `.akh` wrapper contract.

Unless a plan file says otherwise at the top, the expected end state is:

- `cargo build` can pass.
- Existing tests can pass.
- Any new test named in the plan can pass.

Active task list:

- [x] `01-page-render-plan-core.md`
- [x] `02-query-table-pagination-and-column-appearance.md`
- [x] `03-page-set-editor-widget-tree.md`
- [x] `04-multi-selection-and-aggregated-inspector.md`
- [x] `05-preview-grid-and-pdf-first-rendering.md`
- [x] `06-final-test-matrix-and-docs.md`
- [x] `07-page-widget-creation-and-current-date-split.md`
- [x] `08-editor-snapping-and-page-guides.md`
