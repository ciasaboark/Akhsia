# Shared Page-Layout Renderer Plan

## Implementation State

- Startup checks: complete
- Default branch: main
- Feature branch: feature/2026-page-layout-shared-renderer
- Started from: 66c5f60165a95dfab84c30785ee293f582dcff1e
- Milestone goals: written in `01-10` goal documents
- Tickets: written for milestones 1 through 10
- Completed: tickets 001-008
- Next ticket: 009
- Updated: plan README with completion status
- Updated: plan README with completion status
- Updated: plan README with completion status

## Goal

Build a shared page-layout renderer seam so the editor preview and PDF export can use the same rendering decisions for layout, clipping, alignment, pagination, and widget ordering.

The plan will focus on moving backend-independent rendering logic into shared helpers or shared widget renderers, then wiring both preview and PDF export through that seam.

## Milestone Goals

The durable goal documents for this plan live in `goals/`:

1. `goals/01-shared-renderer-contract.md`
2. `goals/02-backend-neutral-render-context.md`
3. `goals/03-overflow-widget-slice-context.md`
4. `goals/04-widget-render-contract.md`
5. `goals/05-page-render-orchestration-api.md`
6. `goals/06-backend-adapter-boundary.md`
7. `goals/07-render-plan-lookup-and-validation-helpers.md`
8. `goals/08-shared-render-result-shape.md`
9. `goals/09-contract-level-tests.md`
10. `goals/10-preserve-current-split-until-contract-is-in-place.md`

The milestone docs are the scope reference. The ticket queue below is the implementation order for the full plan.

## Scope Notes

- Keep the existing page-layout file-format model unchanged unless a follow-up ticket explicitly needs a model adjustment.
- Do not expand the plan to cover unrelated editor navigation or preview-shell work.
- Keep the tickets small and ordered from shared renderer foundation work to backend-specific integration and parity verification.

## Ticket Queue

This ticket queue covers milestones 1 through 10 in implementation order. Each ticket is intentionally small and self-contained so the local implementation agent can work one ticket at a time and resume safely after context loss.

- [x] `tickets/001-page-render-target-identity-and-labels.md`
- [x] `tickets/002-backend-neutral-render-context.md`
- [x] `tickets/003-overflow-widget-slice-context.md`
- [x] `tickets/004-widget-render-contract.md`
- [x] `tickets/005-shared-page-render-orchestration.md`
- [x] `tickets/006-render-plan-lookup-and-validation-helpers.md`
- [x] `tickets/007-contract-level-tests.md`
- [x] `tickets/008-render-context-base-type-and-constructor.md`
- [ ] `tickets/009-render-context-accessors.md`
- [ ] `tickets/010-render-plan-context-helper.md`
- [ ] `tickets/011-widget-slice-context-type.md`
- [ ] `tickets/012-query-table-slice-resolution-helpers.md`
- [ ] `tickets/013-render-plan-widget-slice-context-helper.md`
- [ ] `tickets/014-slice-context-integration-tests.md`
- [ ] `tickets/015-widget-render-contract-types.md`
- [ ] `tickets/016-widget-render-dispatch-and-legacy-bridge.md`
- [ ] `tickets/017-widget-render-contract-integration-tests.md`
- [ ] `tickets/018-shared-page-render-orchestration-entry-point.md`
- [ ] `tickets/019-orchestration-target-selection-and-ordering.md`
- [ ] `tickets/020-orchestration-integration-tests.md`
- [ ] `tickets/021-pdf-adapter-boundary.md`
- [ ] `tickets/022-preview-adapter-boundary.md`
- [ ] `tickets/023-adapter-boundary-tests.md`
- [ ] `tickets/024-render-target-lookup-and-continuation-validation.md`
- [ ] `tickets/025-render-plan-object-and-label-lookups.md`
- [ ] `tickets/026-lookup-helper-tests.md`
- [ ] `tickets/027-shared-render-result-type.md`
- [ ] `tickets/028-render-result-helpers-and-aggregation.md`
- [ ] `tickets/029-render-result-tests.md`
- [ ] `tickets/030-contract-level-regression-suite.md`
- [ ] `tickets/031-preserve-existing-preview-and-pdf-split.md`
- [ ] `tickets/032-migration-safety-tests.md`

## Notes

- This plan is intended to replace duplicated widget drawing logic in the preview and PDF paths with a shared renderer structure.
- Preview and PDF should continue to match visually for page-layout widgets once the shared seam is in place.
