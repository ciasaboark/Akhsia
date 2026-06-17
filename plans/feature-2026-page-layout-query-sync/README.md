# Page-Layout Query Sync Plan

## Implementation State

- Startup checks: complete
- Default branch: main
- Feature branch: feature/2026-page-layout-query-sync
- Started from: e143096229cf2f0aa91047e08cbc426eccc1850b
- Plan status: complete
- Milestone goals: 1a, 1b, 1c, 1d, 1e, 1f, 1g, 2a, 2b, 2c, 2d, 2e, 2f, 3a, 3b, 3c, 3d, 3e, 3f, 4a, 4b, 4c, 4d, 4e complete
- Review follow-up tickets: added for milestone 1 persistence and diff fixes
- Tickets: written for milestones 1 through 4
- Next ticket: none

## Goal

Keep report queries and page-layout rendering in sync by adding a shared path for default page-set creation, query removal reconciliation, renderer-side query-table sizing, and page-count refresh logic.

This plan will focus on the report/editor handoff and the renderer gaps that are needed to make query-driven page sets behave consistently after queries are added, removed, or re-run.

## Milestones

1. Query reconciliation after the report editor applies changes.
2. Shared default page-set synthesis for queries and report upgrades, including query UUID migration and renderer bounding-box coverage.
3. Renderer-side query-table sizing, thumbnail rendering, and page-count refresh helpers.
4. Renderer/runtime follow-up work for thumbnail cancellation, parity tests, refresh invalidation, and lightweight failure logging.

## Scope Notes

- Query identifiers in milestone 1 use the report's existing unique query names.
- Milestone 2 will add persisted UUIDs for queries, bump the `.akh` version, and upgrade older reports by generating UUIDs for legacy queries.
- Add app-level reconciliation after the report editor applies changes so new queries create page sets and deleted queries remove only query-exclusive page sets.
- Add a generic helper for synthesizing a default page set for a query so both new-query creation and legacy report upgrades can share the same logic.
- Define query-table measurement and default styling rules in code so widths can be auto-calculated deterministically.
- Replace the page-set browser placeholder tiles with real rendered thumbnails once the renderer path is ready.
- Add a renderer-level fallback path that lets every widget kind draw at least a bounding box when a full visual treatment is not ready yet.
- Keep the plan flexible enough to support a future user-designed default page-set template without changing the call sites.

## Ticket Queue

Milestone 1 covers the report-editor/app reconciliation path.

- [x] `tickets/1a-report-editor-query-diff-payload.md`
- [x] `tickets/1b-app-query-reconciliation-and-page-set-cleanup.md`
- [x] `tickets/1c-query-reconciliation-regression-tests.md`
- [x] `tickets/1d-persist-reconciled-page-sets-back-into-report-state.md`
- [x] `tickets/1e-create-page-sets-for-added-queries-from-the-diff.md`
- [x] `tickets/1f-capture-original-query-snapshot-for-edit-diff.md`
- [x] `tickets/1g-preserve-static-page-sets-during-query-removal.md`

Milestone 2 covers query identity migration, default page-set synthesis, and renderer-side coverage.

- [x] `tickets/2a-query-uuid-migration-and-report-upgrade.md`
- [x] `tickets/2b-default-page-set-synthesis-helper.md`
- [x] `tickets/2c-query-table-default-styles-and-auto-sizing.md`
- [x] `tickets/2d-widget-bounding-box-renderer-coverage.md`
- [x] `tickets/2e-query-uuid-based-reconciliation.md`
- [x] `tickets/2f-default-layout-fallback-for-all-queries.md`

Milestone 3 covers async thumbnails and page-count refresh behavior in the browser.

- [x] `tickets/3a-async-thumbnail-generation-and-browser-wiring.md`
- [x] `tickets/3b-page-count-invalidation-and-rerender-refresh.md`
- [x] `tickets/3c-thumbnail-failure-fallback.md`
- [x] `tickets/3d-continuation-label-refresh-integration.md`
- [x] `tickets/3e-deterministic-query-diff-ordering.md`
- [x] `tickets/3f-legacy-query-table-uuid-resolution.md`
- [x] `tickets/3g-reusable-page-count-recalculation-helper.md`
- [x] `tickets/3h-page-count-helper-uses-live-query-results.md`

Milestone 4 covers renderer/runtime hardening and parity follow-up.

- [x] `tickets/4a-thumbnail-job-cancellation-and-deduping.md`
- [x] `tickets/4b-render-result-parity-tests.md`
- [x] `tickets/4c-report-refresh-invalidation-hooks.md`
- [x] `tickets/4d-thumbnail-failure-logging-and-recovery.md`
- [x] `tickets/4e-remove-unused-page-setup-label-helper.md`

## Notes

- The query-table auto-sizing work should be reusable for both initial default page-set creation and later content-fit recalculation.
- The page-count helper should assume column widths stay fixed when a query is re-run, while row counts may change.
- Thumbnail caching is intentionally out of scope for this plan and can be handled later.
- Milestone 3 will cover the actual browser thumbnail rendering and page-count refresh helpers, plus the reusable page-count recalculation helper needed to keep preview navigation current after page-set edits.
- Milestone 4 will stay non-editor and focus on runtime behavior, cancellation, parity, and lightweight failure reporting.
