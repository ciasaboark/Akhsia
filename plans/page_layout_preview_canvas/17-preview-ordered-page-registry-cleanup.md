# Ticket 17: Rebuild the preview ordered-page registry once per refresh

## Goal

Fix the preview rebuild path so the ordered page list is rebuilt once per refresh, not once per page-set section. The rebuild must also clear the page-widget registry before repopulating it so removed pages do not leave stale widget references behind.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer.rs`
- Add or update tests in `src/ui/workspace/page_layout/renderer/viewer.rs`

## Required Types And Functions

Add a private helper in `viewer.rs`:

- `fn collect_ordered_pages(page_sets: &[PageSetSummary], report_title: &str) -> Vec<PreviewPageRefV1>`

This helper must:
- call `build_rendered_page_order(page_sets, report_title)` exactly once
- return the resulting vector unchanged
- not mutate any shared state

Update `rebuild_viewer_sections(...)` so that it:
- clears `page_widgets` before repopulating the grid
- calls `collect_ordered_pages(...)` once after all page-set sections are built
- writes that single ordered-page vector into the shared `ordered_pages` registry
- does not extend the ordered-page registry inside the per-page-set loop

Do not change selection behavior, keyboard handling, or zoom behavior in this ticket.

## Tests To Add

Add a regression test in `viewer.rs` named:

- `collect_ordered_pages_returns_each_page_once_across_multiple_page_sets`

The test must:
- build two `PageSetSummary` values with more than one page each
- call `collect_ordered_pages(...)`
- assert that the returned vector contains each page exactly once
- assert that the order is page-set order first, then page index order within each page set

## Verification

Run:

- `cargo build`
- `cargo test ui::workspace::page_layout::renderer::viewer`
