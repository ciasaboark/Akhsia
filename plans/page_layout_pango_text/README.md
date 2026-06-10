# Page Layout Pango Text Plan

## Implementation state

- Startup checks: complete
- Feature branch: `features/page-layout`
- Uncommitted changes: verified none (before starting ticket 08)
- Tickets 08-09: complete (commit 8682a8b)
- Ticket 15: complete (measurement callback now returns width instead of height)
- Ticket 16: complete (vertical centering helper added, applied to editor and renderer paths)
- Ticket 17: complete (dead-code cleanup finished; focused verification passed)
- Ticket 18: complete (query-table preview now preserves saved styles and measured widths)
- Ticket 19: complete (grid-snap test fixture now sets metric units explicitly)
- Plan status: complete

## Goal
Replace the remaining Cairo text-extents-based text measurement code with a shared Pango-based text layout path.

When a ticket needs to actually draw a `pango::Layout` into a Cairo context, it should use the `pangocairo` crate APIs (`create_layout()` / `show_layout()`), not a `pango::cairo` module path.

The new path must keep the current report-unit model intact:

- widget sizes stay in `mm` / `inches` in the saved model
- drawing code converts those sizes into the renderer's working units
- the widget bounds remain a hard clip for long text
- alignment must continue to work even when the text is longer than the frame
- watermark text must continue to support rotation and tiling
- query-table width measurement must use actual font metrics instead of character counts

## Working Rules

- Work the ticket files one at a time, from top to bottom.
- Do not skip ahead.
- Keep each ticket small enough to finish quickly.
- Prefer 1 to 4 source changes per ticket and 1 to 4 tests per ticket.
- If a ticket says to add tests, use the exact test names from that ticket.
- If a ticket says `cargo build` and `cargo test` should pass, run both before finishing that ticket.
- After implementing a ticket, mark its checkbox as complete in this README.

## Milestones

- Tickets `01` through `03` are the shared-helper and editor-widget milestones.
- Tickets `04` and `05` are the editor watermark milestones.
- Tickets `06` and `07` are the query-table measurement milestones.
- Tickets `08` and `09` are the query-table preview milestones.
- Tickets `10` and `11` are the renderer preview milestones.
- Tickets `12` and `13` are the renderer PDF milestones.
- Ticket `14` is the final integration and verification milestone.
- Tickets `15` through `17` are the post-review correction and cleanup milestone.
- Tickets `18` and `19` are the post-review bugfix and verification follow-up milestone.

## Ticket Queue

- [x] [01-shared-pango-text-layout-helpers.md](./01-shared-pango-text-layout-helpers.md)
- [x] [02-editor-text-frame-pango-preview.md](./02-editor-text-frame-pango-preview.md)
- [x] [03-editor-current-date-pango-preview.md](./03-editor-current-date-pango-preview.md)
- [x] [04-editor-watermark-preview-measurement.md](./04-editor-watermark-preview-measurement.md)
- [x] [05-editor-watermark-repeat-spacing.md](./05-editor-watermark-repeat-spacing.md)
- [x] [06-query-table-measurement-candidates.md](./06-query-table-measurement-candidates.md)
- [x] [07-query-table-measurement-widths.md](./07-query-table-measurement-widths.md)
- [x] [08-query-table-editor-header-preview.md](./08-query-table-editor-header-preview.md)
- [x] [09-query-table-editor-body-preview.md](./09-query-table-editor-body-preview.md)
- [x] [10-renderer-preview-text-frame-and-date.md](./10-renderer-preview-text-frame-and-date.md)
- [x] [11-renderer-preview-watermark.md](./11-renderer-preview-watermark.md)
- [x] [12-renderer-pdf-text-frame-and-date.md](./12-renderer-pdf-text-frame-and-date.md)
- [x] [13-renderer-pdf-watermark.md](./13-renderer-pdf-watermark.md)
- [x] [14-final-integration-and-verification.md](./14-final-integration-and-verification.md)
- [x] [15-query-table-preview-measurement-and-alignment-fix.md](./15-query-table-preview-measurement-and-alignment-fix.md)
- [x] [16-text-layout-vertical-centering.md](./16-text-layout-vertical-centering.md)
- [x] [17-dead-code-cleanup.md](./17-dead-code-cleanup.md)
- [x] [18-query-table-editor-preview-style-preservation-and-width-alignment.md](./18-query-table-editor-preview-style-preservation-and-width-alignment.md)
- [x] [19-grid-snap-test-fixture-fix.md](./19-grid-snap-test-fixture-fix.md)

## Required Order

1. `01-shared-pango-text-layout-helpers.md`
2. `02-editor-text-frame-pango-preview.md`
3. `03-editor-current-date-pango-preview.md`
4. `04-editor-watermark-preview-measurement.md`
5. `05-editor-watermark-repeat-spacing.md`
6. `06-query-table-measurement-candidates.md`
7. `07-query-table-measurement-widths.md`
8. `08-query-table-editor-header-preview.md`
9. `09-query-table-editor-body-preview.md`
10. `10-renderer-preview-text-frame-and-date.md`
11. `11-renderer-preview-watermark.md`
12. `12-renderer-pdf-text-frame-and-date.md`
13. `13-renderer-pdf-watermark.md`
14. `14-final-integration-and-verification.md`
15. `15-query-table-preview-measurement-and-alignment-fix.md`
16. `16-text-layout-vertical-centering.md`
17. `17-dead-code-cleanup.md`
18. `18-query-table-editor-preview-style-preservation-and-width-alignment.md`
19. `19-grid-snap-test-fixture-fix.md`

## Notes

- The shared helper layer should live under `src/ui/workspace/page_layout/common/`.
- The helper tickets should stay pure and should not attempt to paint text themselves.
- The preview/editor text widgets should use that helper layer instead of raw `text_extents()` placement.
- If a ticket needs to paint a `pango::Layout` into a Cairo context, use `pangocairo::create_layout()` / `pangocairo::show_layout()` explicitly.
- Do not use a `pango::cairo` module path anywhere in the implementation.
- The renderer preview and PDF paths should share the same measurement and alignment rules so preview and export stay visually consistent.
- The plan should avoid adding third-party dependencies unless a human explicitly approves one.
- The watermark, query-table, and renderer work are intentionally split so each ticket stays small and deterministic for a zero-temperature local agent.
- Follow-up tickets should prefer the smallest fix that restores correctness and verification without reworking unrelated code.
