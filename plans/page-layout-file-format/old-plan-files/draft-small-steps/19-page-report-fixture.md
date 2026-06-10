# 19-page-report-fixture: Add page report save/load fixture

Expected result: `cargo build` should pass after this task.

## Goal

Add one realistic v5 page report fixture test that covers text, line, and query table persistence.

## Target Files

- `tests/fixtures/page_report_v5_minimal.json`
- Existing storage tests in `src/report_storage.rs`, or a new integration test if exported APIs allow it

## Steps

- [ ] Add a fixture with `format_version: 5`.
- [ ] Include one query named `inventory`.
- [ ] Use `layout.kind = "page"`.
- [ ] Include one page definition with Letter/Portrait/0.25 inch margins.
- [ ] Include one line object.
- [ ] Include one title text frame using the report-title text run.
- [ ] Include one query table bound to `inventory`.
- [ ] Give the query table at least two columns.
- [ ] One column should be plain and visible.
- [ ] One column should use `header_text`.
- [ ] Add a test that deserializes the fixture.
- [ ] Re-serialize and deserialize again, then assert object count and column order are preserved.
- [ ] Do not execute SQL.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

The fixture test is expected to pass.

