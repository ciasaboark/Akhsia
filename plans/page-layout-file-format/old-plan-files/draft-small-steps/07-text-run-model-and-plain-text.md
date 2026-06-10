# 07-text-run-model-and-plain-text: Add text run model and plain text rendering

Expected result: `cargo build` should pass after this task.

## Goal

Add a small deterministic helper that renders text frame content into plain text using caller-provided context.

## Target Files

- `src/state/report_layout.rs`
- Or a new file: `src/state/report_text_runs.rs`
- If adding a new file, update `src/state/mod.rs`.

## Steps

- [ ] Add `TextRunV1` if it does not already exist.
- [ ] Include variants for static text, report title, report author, current date/time, current page number, total pages, prompts, query row count, and database info.
- [ ] Add a small context struct such as `TextRunRenderContextV1`.
- [ ] Implement a pure helper that renders `&[TextRunV1]` to `String`.
- [ ] Static text appends its value.
- [ ] Report title uses context title.
- [ ] Report author uses context author or empty string.
- [ ] Current date/time uses caller-provided formatted text if present.
- [ ] Page numbers use caller-provided current/total numbers if present.
- [ ] Prompt/query/database tokens may render empty strings when context is absent.
- [ ] Do not measure fonts, wrap text, paginate, render PDF, or execute SQL.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add tests for static text plus report title, and current page plus total pages. These tests are expected to pass.

