# 21-final-persistence-rule-tests: Add final persistence rule tests

Expected result: `cargo build` should pass after this task.

## Goal

Add focused tests that protect the most important v5 persistence rules.

## Target Files

- Existing report layout/storage tests, or a small new test file if APIs are available

## Steps

- [ ] Test that styling is stored on `QueryTableColumnV1`, not `ReportQuery`.
- [ ] Test that header rename is stored as `header_text`.
- [ ] Test that changing `header_text` does not change query SQL or query name.
- [ ] Test that hidden columns are preserved with `visible: false`.
- [ ] Test that refresh does not delete missing/unresolved columns.
- [ ] Test that generated pages are not present in the saved layout model.
- [ ] Keep tests small and independent.
- [ ] Do not execute SQL.
- [ ] Do not require a renderer.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

These tests are expected to pass. If any rule cannot be tested because an earlier model field still does not exist, add a note to this file and keep the test focused on the rules that exist.

