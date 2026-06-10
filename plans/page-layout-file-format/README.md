# Akh Page Layout Implementation Plan

This folder contains the active implementation plan for the remaining `.akh`
v5 page layout work after A4/A5.

Older drafts live under `old-plan-files/`. Do not implement files from
`old-plan-files/` unless a human explicitly asks for one of those files.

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
- Treat build or test failures as warnings unless the plan file explicitly says
  the task is expected to fail. Include the failing command and the first useful
  compiler/test error in your final response.

Unless a plan file says otherwise at the top, the expected end state is:

- `cargo build` can pass.
- Existing tests can pass.
- Any new test named in the plan can pass.

Active task list:

- [x] `01-page-setup-default-letter.md`
- [x] `02-page-definition-default-builder.md`
- [x] `03-layout-geometry-primitives.md`
- [x] `04-stroke-model.md`
- [x] `05-page-object-kind.md`
- [x] `06-page-object-struct.md`
- [x] `07-render-order-helper.md`
- [x] `08-page-layout-validation-module.md`
- [x] `09-validate-page-object-geometry.md`
- [x] `10-image-asset-fields.md`
- [x] `11-image-asset-lookup.md`
- [x] `12-validate-image-references.md`
- [x] `13-validate-query-table-references.md`
- [x] `14-text-run-model.md`
- [x] `15-text-run-plain-text-renderer.md`
- [x] `16-text-frame-constructors.md`
- [x] `17-line-object-constructor.md`
- [x] `18-query-table-column-source.md`
- [x] `19-current-query-column-model.md`
- [x] `20-query-column-match-by-identity.md`
- [x] `21-query-column-match-by-index.md`
- [x] `22-query-table-refresh-append-new.md`
- [x] `23-query-table-refresh-update-last-seen.md`
- [x] `24-value-format-model.md`
- [x] `25-value-format-renderer.md`
- [x] `26-conditional-format-condition-model.md`
- [x] `27-conditional-format-style-merge.md`
- [x] `28-default-page-layout-shell.md`
- [x] `29-default-page-layout-decorations.md`
- [x] `30-save-page-layout-with-default-builder.md`
- [x] `31-page-report-fixture.md`
- [x] `32-defaults-documentation.md`
- [x] `33-final-persistence-rule-tests.md`
