# Plan: Page Layout Workflow

Branch: `feature/2026-page-layout-workflow` (from `testing`)
UAT catalog and evidence live outside the repo in `/tmp/claude-feature-2026-page-layout-workflow/uat/`.

## Goal

Make the whole page-layout report workflow work end to end: create, design, preview,
export PDF, print, save and reopen. The default table layout stays a plain view of
the SQL result; all formatting features apply to page layout only. Layout data is
stored in the `.akh` file; result data never is.

## Rules

- Implement one milestone at a time. At the end of each milestone: `cargo build`,
  `cargo test`, then run the UAT tests the milestone lists, then commit.
- Do not push, and do not merge into `testing`.
- Formatting fields are added with serde defaults so older `.akh` files load unchanged.
- A final full UAT round must pass with no code changes during the round.

## Column width rule

Widths are measured against the table data widget hosting the column. A column resized
wider than that: clamp to the widget width if it is alone on its page; otherwise push it
one page right. Shrinking may pull a pushed column back left; borders count toward fit.

## Milestones

- [ ] M0 Baseline: build, fabricate UAT SQLite DB, UAT harness script (Xvfb + openbox)
- [ ] M1 Entry point and page setup: convert/create page layout, report-level page setup, last view restored
- [ ] M2 Widgets and design workflow fixes found while composing a page
- [ ] M3 Page viewer: full pages visible, scrolling, zoom, thumbnails for all pages
- [ ] M4 Column management: rename, hide/show with hidden-column UI, reorder, drag and drop, resize
- [ ] M5 Column pagination: push/pull across pages, clamp rule
- [ ] M6 SQL change reconciliation and style inheritance for new columns
- [ ] M7 Text styles and cell backgrounds (header cell, whole header, body column)
- [ ] M8 Data formats (number, currency, percent, date)
- [ ] M9 Table borders
- [ ] M10 PDF export with page selection
- [ ] M11 Print dialog with page selection
- [ ] M12 Persistence and stability
- [ ] M13 Robustness fixes, docs, final clean UAT round

## Implementation State

Feature branch: feature/2026-page-layout-workflow
Started from: 308a13c (testing)
