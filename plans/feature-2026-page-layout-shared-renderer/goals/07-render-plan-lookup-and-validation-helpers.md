# Goal 7: Render-Plan Lookup And Validation Helpers

## Outcome

Define the shared render-plan lookup and validation helpers that answer whether a render target exists, which page objects belong to that target, and which continuation slices are valid for a page.

This milestone keeps the renderer from guessing. Before anything is drawn, the shared plan should be able to say whether a target is valid, what objects belong to it, and how many continuation slices exist for it.

## Changes Needed

1. Add render-target existence checks.
- Add helpers that determine whether a requested page target exists in the derived render plan.
- Make the check include both logical page existence and continuation-slice validity.
- Reject out-of-range continuation requests before rendering starts.

2. Add page-object lookup helpers for one target.
- Add helpers that return the set of page objects assigned to one render target.
- Keep the lookup based on the derived render plan rather than on raw saved page objects.
- Make the lookup stable for preview, PDF, and async single-page rendering jobs.

3. Add continuation-slice discovery helpers.
- Add helpers that compute how many continuation slices a page has.
- Return enough data for the renderer to label and iterate the available slices safely.
- Keep the calculation aligned with the same pagination rules used by the shared render plan.

4. Add lookup helpers for page labels and numbering.
- Resolve the user-facing page number label from the target and its continuation index.
- Keep label generation consistent across preview and PDF output.
- Make the label helper reusable by both the renderer and any page-set preview job.

5. Add validation helpers for single-page rendering jobs.
- Allow the renderer to validate a single requested page target without needing to emit the whole document.
- Make invalid page or continuation requests fail before any draw work starts.
- Keep validation errors backend-neutral and easy to surface in preview or export code.

6. Keep lookup results backend-neutral.
- Return logical render-plan data only.
- Do not emit PDF content, GTK textures, or Cairo draw commands in these helpers.
- Keep the helpers reusable by both orchestration and adapter layers.

7. Add tests for target validation and lookup.
- Verify valid page targets resolve successfully.
- Verify invalid continuation offsets are rejected.
- Verify page-object lookup returns the correct objects for a concrete target.
- Verify continuation-slice discovery matches the render plan's pagination rules.

8. Keep the helpers small and composable.
- The orchestration layer should call these helpers, not duplicate their logic.
- The adapter layer should consume their results, not re-derive them.
- The goal is to make render-target resolution deterministic and reusable.

## Notes

- These helpers are the guardrails that keep the renderer from trying to draw pages or overflow slices that do not exist.
- They should work for both whole-plan rendering and one-page asynchronous thumbnail rendering.
- The helpers should be the single source of truth for target validity and page-slice lookup.
