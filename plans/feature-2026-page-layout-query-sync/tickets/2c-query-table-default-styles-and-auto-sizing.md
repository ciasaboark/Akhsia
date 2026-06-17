# Ticket 006: Query-table default styles and auto-sizing

## Goal

Define the default query-table font/style constants in code and use them to auto-calculate query-table column widths from measured content.

## Scope

- Add a small constants module for query-table typography and spacing defaults.
- Keep the constants hard-coded for now so the values are deterministic and easy to reuse.
- Prefer a dedicated constants file under the page-layout common modules so both editor and renderer code can read the same values.
- Include explicit constants for header font size, body font size, row padding, column padding, and the minimum column width floor.
- Reuse the existing text-measurement helper path to compute required column widths.
- Make the sizing helper usable both during default page-set creation and later when a table needs to fit its contents again.
- Persist the calculated widths back into the query-table model.
- Keep the sizing helper independent from any future user template controls.

## Types and helpers

- Add `QueryTableTypographyV1` with at least these fields:
  - `header_font_size_points: f64`
  - `body_font_size_points: f64`
  - `row_padding_points: f64`
  - `column_padding_points: f64`
  - `minimum_column_width_points: f64`
- Add a `DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1` constant in a dedicated `query_table_defaults.rs` module with these values:
  - `header_font_size_points: 14.0`
  - `body_font_size_points: 10.0`
  - `row_padding_points: 4.0`
  - `column_padding_points: 10.0`
  - `minimum_column_width_points: 50.0`
- Add `fn measure_query_table_column_widths(columns: &[QueryTableColumnV1], rows: &[ResultRow], typography: &QueryTableTypographyV1, measure_text: &dyn Fn(&str, f64) -> f64) -> Vec<f64>`.
- Make the helper:
  - measure the visible label and visible cell candidates for each column
  - reserve padding around the widest measured string
  - clamp the result to the minimum column width floor
- Add `fn apply_query_table_column_widths(table: &mut QueryTableObjectV1, widths: Vec<f64>)` or an equivalent helper that writes the measured widths back to the model.
- Keep the existing `query_table_column_widths` helper as the measurement primitive if the new helper can wrap it cleanly.
- Have the caller pass the header/body font size values from `QueryTableTypographyV1` into the measuring callback so the width math stays deterministic and testable.

## Files likely involved

- `src/ui/workspace/page_layout/common/query_table.rs`
- `src/ui/workspace/page_layout/common/query_table_defaults.rs` or a similarly named new constants module
- `src/ui/workspace/page_layout/editor/widgets/query_table/mod.rs`
- `src/ui/workspace/page_layout/common/layout_adapter.rs`

## Checklist

- [ ] Add the query-table style constants module.
- [ ] Wire the auto-sizing helper to the existing measurement path.
- [ ] Persist computed widths back into the model.
- [ ] Add doc comments on the constants and helper functions.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify:
  - the constants module exposes the expected default typography values
  - measured text produces stable widths for the same inputs
  - calculated widths are written back into the saved query-table columns
  - the same defaults drive both initial synthesis and later content-fit recalculation

## Verification

- `cargo test ui::workspace::page_layout::common::query_table -- --nocapture`
- `cargo test ui::workspace::page_layout::editor::widgets::query_table -- --nocapture`

## Commit

- Commit after the ticket passes verification.
