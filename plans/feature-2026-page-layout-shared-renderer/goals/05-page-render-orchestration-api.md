# Goal 5: Top-Level Page Rendering Orchestration API

## Outcome

Define the shared page-rendering orchestration API that takes a render target plus a derived page plan and coordinates the draw order for that specific page slice.

This milestone is the first place where the shared renderer becomes an actual page-level coordinator. It does not emit PDF bytes or preview textures itself; instead, it decides which widgets belong on the requested page target, orders them deterministically, and calls each widget's render contract with the correct context.

## Changes Needed

1. Add a shared page renderer entry point.
- Create one backend-neutral entry point that accepts a derived page plan and a concrete page render target.
- Make the entry point suitable for both whole-plan iteration and single-page rendering jobs.
- Keep the entry point independent of Cairo, PDF, GTK, and texture output.

2. Resolve the requested page target before rendering starts.
- Use the precomputed render-target list from the earlier milestone to find the requested page.
- Reject invalid page or continuation requests before any widget drawing occurs.
- Make sure the renderer can address both a full document pass and one isolated page.

3. Choose the correct widget slice for the page target.
- Select the widgets that belong on the requested page slice.
- Pass the resolved slice context to widgets that need it.
- Keep the slice choice in the orchestration layer instead of inside each widget.

4. Order widgets deterministically.
- Sort widgets in the same render order used by the existing page layout.
- Preserve z-order and stable tie-breaking so preview and PDF stay identical.
- Ensure the orchestration layer is the single place that decides the page draw order.

5. Dispatch widgets through the shared render contract.
- Call each widget's shared render method or trait implementation from the orchestration layer.
- Pass the backend-neutral render context and any slice context needed by the widget.
- Keep the dispatcher agnostic about the final output backend.

6. Add page-level bookkeeping for render completion.
- Track enough information for one page target to be rendered independently.
- Make the orchestration layer suitable for async thumbnail generation as well as full-plan export.
- Keep the result shape backend-neutral.

7. Keep output emission out of the orchestration layer.
- Do not write PDF bytes in this milestone.
- Do not create GTK textures or Cairo surfaces in this milestone.
- Leave those conversions to backend adapters that consume the orchestration output.

8. Add orchestration-level tests.
- Verify the entry point renders the correct widgets for a requested page target.
- Verify widgets are ordered consistently.
- Verify invalid page targets are rejected before rendering.
- Verify the orchestration layer can be used for a single page without needing the whole document to be emitted.

9. Keep the API stable for backend adapters.
- Design the orchestration surface so preview and PDF backends can both call it without special cases.
- Avoid baking preview-only or PDF-only assumptions into the API.
- The goal is to make page rendering coordination reusable, not to commit to one final output format.

## Notes

- This milestone is about page-level orchestration, not yet the backend-specific emission step.
- The orchestration API should be the shared path that preview and PDF use to decide what to draw.
- The output adapters remain separate so the plan can still support both thumbnail rendering and PDF export cleanly.
