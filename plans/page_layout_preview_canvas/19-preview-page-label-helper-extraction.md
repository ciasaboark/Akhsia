# Ticket 19: Move page-number label helpers out of the zoom module

## Goal

Separate the page-number label generation helpers from the zoom helper module. `viewer_zoom.rs` should stay focused on zoom math and card sizing; page-number label generation should live in its own renderer helper module.

## Files To Change

- Add `src/ui/workspace/page_layout/renderer/viewer_labels.rs`
- Modify `src/ui/workspace/page_layout/renderer/viewer_zoom.rs`
- Modify `src/ui/workspace/page_layout/renderer/viewer.rs`
- Modify `src/ui/workspace/page_layout/renderer/mod.rs`
- Add or update tests in `src/ui/workspace/page_layout/renderer/viewer_labels.rs`

## Required Types And Functions

Create a new module `viewer_labels.rs` with these `pub(crate)` helpers:

- `page_labels_for_page_set(page_set: &PageSetSummary, report_title: &str) -> Vec<String>`
- `page_number_labels(page_count: usize) -> Vec<String>`
- `excel_column_label(index: usize) -> String`

The new module must behave exactly like the current logic:
- one rendered row should number pages `1`, `2`, `3`, ...
- multiple rendered rows should number pages `1A`, `1B`, `1C`, ...
- after `Z`, labels must continue as Excel-style column names such as `AA`, `AB`, `AC`, ...

Update `viewer_zoom.rs` so it only keeps zoom-related helpers and `page_card_size_px(...)`.

Update `viewer.rs` so it imports `page_labels_for_page_set(...)` from `viewer_labels.rs` instead of `viewer_zoom.rs`.

## Tests To Add

Add tests in `viewer_labels.rs` named:

- `page_number_labels_returns_numeric_labels_for_a_single_row`
- `page_number_labels_returns_excel_style_labels_for_multiple_rows`
- `excel_column_label_continues_past_z`

These tests must verify:
- a one-row page count returns numeric labels starting at `1`
- a multi-row page count uses the row-prefixed format
- labels continue past `Z` using Excel-style suffixes

## Verification

Run:

- `cargo build`
- `cargo test ui::workspace::page_layout::renderer::viewer_labels`
