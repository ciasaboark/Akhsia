# Shared Page-Layout Renderer Plan

## Implementation State

- Startup checks: complete
- Default branch: main
- Feature branch: feature/2026-page-layout-shared-renderer
- Started from: 66c5f60165a95dfab84c30785ee293f582dcff1e
- Milestone goals: written in `01-10` goal documents
- Tickets: written for milestones 1 through 10 plus milestone 5 touch-up tickets and milestone 8 follow-up tickets
- Completed: tickets 1a-6c, 7a-7c, 8a, 8b, 8c, 8d, 8e, 9a, 10a, 10b, 10c, 10d, 10e, 10f
- Next ticket: none (plan complete)
- Updated: plan README with completion status for tickets 2c-6c, 7a-7c, 8a, 8b, 8c, 8d, 8e, 9a, 10a, 10b, 10c, 10d, 10e, 10f and added milestone 10 follow-up tickets 10c-10f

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

- [x] `tickets/1a-page-render-target-identity-and-labels.md`
- [x] `tickets/1b-backend-neutral-render-context.md`
- [x] `tickets/1c-overflow-widget-slice-context.md`
- [x] `tickets/1d-widget-render-contract.md`
- [x] `tickets/1e-shared-page-render-orchestration.md`
- [x] `tickets/1f-render-plan-lookup-and-validation-helpers.md`
- [x] `tickets/1g-contract-level-tests.md`
- [x] `tickets/2a-render-context-base-type-and-constructor.md`
- [x] `tickets/2b-render-context-accessors.md`
- [x] `tickets/2c-render-plan-context-helper.md`
- [x] `tickets/3a-widget-slice-context-type.md`
- [x] `tickets/3b-query-table-slice-resolution-helpers.md`
- [x] `tickets/3c-render-plan-widget-slice-context-helper.md`
- [x] `tickets/3d-slice-context-integration-tests.md`
- [x] `tickets/4a-widget-render-contract-types.md`
- [x] `tickets/4b-widget-render-dispatch-and-legacy-bridge.md`
- [x] `tickets/4c-widget-render-contract-integration-tests.md`
- [x] `tickets/5a-shared-page-render-orchestration-entry-point.md`
- [x] `tickets/5b-orchestration-target-selection-and-ordering.md`
- [x] `tickets/5c-orchestration-integration-tests.md`
- [x] `tickets/5d-legacy-widget-dispatch-fallback.md`
- [x] `tickets/5e-shared-render-result-draw-operation-aggregation.md`
- [x] `tickets/5f-shared-page-render-uses-widget-slice-helper.md`
- [x] `tickets/5g-render-plan-context-error-propagation.md`
- [x] `tickets/5h-render-target-validation-and-label-hardening.md`
- [x] `tickets/5i-legacy-widget-fallback-implementation.md`
- [x] `tickets/5j-legacy-fallback-test-correction.md`
- [x] `tickets/5k-draw-operation-ordering-assertions.md`
- [x] `tickets/5l-render-target-label-defensive-guard.md`
- [x] `tickets/6a-pdf-adapter-boundary.md`
- [x] `tickets/6b-preview-adapter-boundary.md`
- [x] `tickets/6c-adapter-boundary-tests.md`
- [x] `tickets/7a-render-target-lookup-and-continuation-validation.md`
- [x] `tickets/7b-render-plan-object-and-label-lookups.md`
- [x] `tickets/7c-lookup-helper-tests.md`
- [x] `tickets/8a-shared-render-result-type.md`
- [x] `tickets/8b-render-result-helpers-and-aggregation.md`
- [x] `tickets/8c-render-result-tests.md`
- [x] `tickets/8d-shared-render-result-type-consolidation.md`
- [x] `tickets/8e-render-result-aggregation-ordering.md`
- [x] `tickets/9a-contract-level-regression-suite.md`
- [x] `tickets/10a-preserve-existing-preview-and-pdf-split.md`
- [x] `tickets/10b-migration-safety-tests.md`
- [x] `tickets/10c-legacy-widget-fallback-bridge.md`
- [x] `tickets/10d-migration-safety-test-correction.md`
- [ ] `tickets/10e-legacy-fallback-real-output.md`
- [ ] `tickets/10f-migration-safety-content-assertions.md`

## Notes

- This plan is intended to replace duplicated widget drawing logic in the preview and PDF paths with a shared renderer structure.
- Preview and PDF should continue to match visually for page-layout widgets once the shared seam is in place.
- The 5d-5h tickets are touch-up work for the contract and orchestration layers before the adapter milestones begin.
- The 5i-5l tickets finished the remaining legacy-fallback and validation rough edges before the adapter milestone.
