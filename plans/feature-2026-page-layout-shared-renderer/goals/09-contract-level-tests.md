# Goal 9: Contract-Level Tests

## Outcome

Define the contract-level tests that prove the shared renderer foundation is behaving correctly before the widget migration begins.

This milestone keeps the plan honest. The shared renderer contract, render-context model, page-target validation, and result-shape helpers all need tests that prove the seam is stable enough to build on.

## Changes Needed

1. Test valid page-target generation.
- Verify that the render-plan helpers generate the correct set of valid page targets.
- Cover both primary pages and continuation pages.
- Make sure the target list matches the pagination rules used elsewhere in the plan.

2. Test page label derivation.
- Verify that labels like `1`, `1A`, and `1B` are derived correctly from the page target and continuation index.
- Keep label generation consistent between the shared renderer and any page-set preview usage.
- Ensure the label logic stays deterministic for async single-page rendering jobs.

3. Test target validation before render.
- Verify that invalid page/continuation combinations are rejected before widget rendering starts.
- Cover out-of-range continuation indexes and nonexistent page targets.
- Ensure the validation happens in the shared contract layer rather than in backend adapters.

4. Test the render context shape.
- Verify that the render context contains the fields needed by simple widgets such as text frames and current-date objects.
- Verify that the render context also exposes the slice-specific fields needed by overflow-aware widgets such as query tables.
- Ensure the context remains backend-neutral and does not require Cairo, GTK, or PDF objects to exist in the caller.

5. Test helper construction paths.
- Verify that the helpers can build a context or target descriptor for a primary page.
- Verify that the same helpers can build a context or target descriptor for a continuation page.
- Keep the test coverage close to the shared render contract so later tickets can rely on the helpers safely.

6. Test render-result compatibility.
- Verify that a single render target produces the shared result shape expected by the rest of the plan.
- Verify that a collection of results can represent the full derived plan in order.
- Keep the result-shape tests aligned with the page-target and context tests.

7. Keep the tests implementation-oriented, not backend-oriented.
- Test the shared contract and orchestration helpers, not Cairo or PDF output details.
- Leave backend emission coverage to later adapter-specific milestones.
- Make the contract tests the first line of defense against breaking the shared renderer seam.

8. Keep the tests stable for later widget migration.
- Avoid coupling the tests to any one output backend.
- Keep the assertions focused on render targets, render context, and result shape.
- The goal is to prove the seam is usable before the widget implementations are moved onto it.

## Notes

- These tests should be written against the shared contract layer, not the preview/PDF output adapters.
- The target, context, and result-shape tests should cover both single-page and multi-page use cases.
- Once these tests pass, later milestones can migrate widgets with much less risk of regressions in the orchestration layer.
