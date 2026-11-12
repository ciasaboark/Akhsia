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

- [x] M0 Baseline: build, fabricate UAT SQLite DB, UAT harness script (Xvfb + openbox)
- [x] M1 Cairo renderer foundation: one Cairo drawing path (Pango text, strokes, fills, images, watermark, query table) replacing pdf-writer and pdfium; PDF via cairo PdfSurface, preview via ImageSurface
- [~] M2 Page viewer (done: 2D grid, zoom, arrows, minimap, switcher, templates, empty state, saved view/page set; open: restore-by-hand UAT): thumbnails for every page, full pages visible, scrolling, zoom; page setup and report-level defaults; last view restored
- [ ] M3 Widgets and design workflow fixes found while composing a page
- [~] M4 Column management (done: rename, hide/restore, width, per-column text style, move left/right, whole-header style; open: drag and drop, hidden-column indicator)
- [~] M5 Column pagination (done: clamp to table width; open: pull-back UAT): push/pull across pages, clamp rule
- [~] M6 SQL change reconciliation and style inheritance (done: new columns inherit uniform header/body style; open: UAT of removed/renamed/duplicate columns)
- [x] M7 Text styles and cell backgrounds (header cell, whole header, body column)
- [x] M8 Data formats (general, number, currency, percent, date; stored per column)
- [x] M9 Table borders (outer, between columns, header/body, between rows; colour, width, dash)
- [x] M10 PDF export with page selection
- [~] M11 Print dialog with page selection (done: GTK print operation; dialog unverifiable in virtual session)
- [ ] M12 Persistence and stability
- [ ] M13 Robustness fixes, docs, final clean UAT round

## Implementation State

Feature branch: feature/2026-page-layout-workflow
Started from: 308a13c (testing)

M0 finding: the preview needs system libpdfium (absent) and the PDF writer only emits Helvetica,
so M1 replaces both with a Cairo renderer. See the temp notes for details.


## Status after UAT-4

- Final UAT round: `/tmp/claude-feature-2026-page-layout-workflow/UAT-4` (50 pass, 5 blocked, 50 not run; no code changes during the round).
- Blocked: the print dialog and printer list (no desktop-portal Print backend in the virtual session).
- Not run: page setup scenarios, adding image/watermark widgets, zoom controls, column rename, undo/redo, number and date formats, pre-branch files, robustness cases. A further round should cover these.
- Stable column identity: SQLite origin metadata (table and column) first, then the parsed SELECT expression (ODBC), then name, then old position.
- Borders are drawn on column edges and do not consume column width.
- Legacy pdf-writer code (`render_page_result_to_pdf_bytes`) is still used by three tests and can be retired later.

## Status after UAT-5

- Latest round: `/tmp/claude-feature-2026-page-layout-workflow/UAT-5` (62 pass, 4 blocked print-dialog, 39 not run). Page numbers are grid rows with Excel-style letters (1A, 1B, ..., AA).
- Found and fixed during preparation: crash when typing non-ASCII text in the New Report SQL editor.
- Not verified: system print dialog; CSV export and save/reopen from the table view in the scripted run.

## Status after UAT-6

- Latest scripted rerun: `/tmp/claude-feature-2026-page-layout-workflow/UAT-6` (45 pass, 4 blocked, 56 not rerun). It covers the navigation rework, print dialog change, border fit and hidden-column badge only through the scripted lifecycle.
- Not done: report-level page setup (the New Page Set dialog already asks for size and orientation); print on Windows and macOS; page set drag-reorder and editor close button not exercised by script.

## Status after UAT-7

- `/tmp/claude-feature-2026-page-layout-workflow/UAT-7`: 51 pass, 4 blocked (print dialog), 52 not rerun. Adds second page set, drag reorder, editor close, Legal/A4, Query Table widget, HiDPI (scale 2) and opening an older file.
- Fixed: segfault when a second page set existed (page-set drop-down re-entrancy in the viewer).
- Still not verified: system print dialog (all platforms), Image widget (file chooser), print Esc fix.

## Status after UAT-8

- `/tmp/claude-feature-2026-page-layout-workflow/UAT-8`: 54 pass, 4 blocked (print dialog), 49 not rerun.
- Added this round: column resize by dragging a header edge (with undo), Escape cancels column drags and resizes, widget delete and undo.
- Remaining unverified: print dialog on every platform, Image widget, dashed border visual check, multiple open reports, long sessions.

## Status after the editor and flow rework

- Added: cell selection with resize handles and auto-fit, Ctrl+A cell cycling, Page Number widget, query binding with a reset warning, two-page new page set view with custom sizes, query binding by order for templates, grid and margin marks, resize cursors, colour pickers with alpha, transparent empty image widgets.
- UAT-8 predates all of these; a new round is needed.
