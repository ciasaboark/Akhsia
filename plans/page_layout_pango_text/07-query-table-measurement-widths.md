# 07 - Query Table Measurement Widths

## Goal
Add a pure helper that converts the query-table text candidates into measured column widths using a width callback.

## Files to Modify

- Update `src/ui/workspace/page_layout/common/query_table.rs`

## Implementation

Add this helper to `src/ui/workspace/page_layout/common/query_table.rs`:

- `pub(crate) fn query_table_column_widths<F>(columns: &[QueryTableColumnV1], rows: &[ResultRow], measure_width: F, horizontal_padding_points: f64, minimum_width_points: f64) -> Vec<f64>`

The helper should:

- call `query_table_column_text_candidates(...)`
- use `widest_text_and_width(...)` to find the widest measured string in each column
- use `required_query_table_column_width(...)` to add padding and enforce the minimum width
- return one width per visible column in the same order as the candidates helper

This ticket must not change any drawing code. It only introduces the pure width helper.

## Tests to Add

Add these unit tests in `src/ui/workspace/page_layout/common/query_table.rs`:

- `query_table_column_widths_prefer_the_measured_widest_string_over_the_longest_string`
- `query_table_column_widths_add_padding_and_respect_the_minimum_width`

The tests should verify:

- proportional-width strings are measured by callback width, not by character count
- the header can win the width search even when a body cell has more characters
- padding is added and the minimum width is respected

## Verification

Run:

- `cargo test ui::workspace::page_layout::common::query_table -- --nocapture`
- `cargo build`

## Completion Criteria

- Query-table width measurement is driven by a font-aware callback.
- The helper is pure and covered by focused tests.
