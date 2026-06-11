# Goal 6: Backend Adapter Boundary

## Outcome

Define the thin backend adapter layer that sits on top of the shared renderer and turns shared draw decisions into backend-specific output for PDF export and preview rendering.

This milestone is the bridge between the shared orchestration layer and the concrete output formats. The adapters should translate drawing operations into PDF bytes or preview imagery, but they should not decide what to draw, how to paginate widgets, or how to choose a page slice.

## Changes Needed

1. Define the PDF export adapter boundary.
- Add a thin adapter that consumes the shared page renderer output and writes PDF content.
- Keep PDF serialization logic separate from the shared render contract and orchestration API.
- Let the adapter handle PDF-specific primitives only after the shared renderer has already decided what to draw.

2. Define the preview rasterization or Cairo adapter boundary.
- Add a thin adapter that consumes the shared page renderer output and produces preview imagery.
- Allow either Cairo drawing or PDF-backed rasterization if the implementation chooses one backend path consistently.
- Keep the adapter focused on output conversion, not on render-plan or widget layout decisions.

3. Keep layout decisions in the shared renderer only.
- Do not let adapters choose widget ordering, continuation pages, or overflow slices.
- Do not let adapters re-derive page labels or render targets.
- Make the shared renderer the only layer that decides what the page should contain.

4. Keep backend-specific primitives isolated.
- PDF adapters may emit content streams, resources, and page objects.
- Preview adapters may emit Cairo commands, RGBA surfaces, textures, or raster buffers.
- The adapters should not leak those types into the shared renderer contract.

5. Define adapter inputs and outputs explicitly.
- Make it clear what the adapter receives from the shared renderer and what it returns to the caller.
- Support full-document export as well as single-page rendering for thumbnails or async refresh jobs.
- Keep the input/output shape stable enough for both preview and PDF backends.

6. Add error handling for adapter conversion failures.
- Surface backend-specific failures as adapter errors rather than shared-renderer failures.
- Keep render-plan validation and target validation in the shared layer.
- Use adapter errors only for translation or backend emission problems.

7. Add adapter-level tests.
- Verify PDF export consumes shared render output without re-deciding layout.
- Verify preview rendering consumes the same shared render output.
- Verify adapter failures are isolated from shared render-plan validation.
- Verify single-page adapter rendering works for async thumbnail jobs.

8. Keep the adapter boundary thin and replaceable.
- Keep the adapters small enough that future backend changes do not require redesigning the renderer core.
- Avoid baking preview-only or PDF-only behavior into the shared renderer.
- The adapters should be swappable implementations of the same shared rendering decisions.

## Notes

- This milestone is about output translation, not render-plan logic.
- The shared renderer should remain backend-neutral; the adapters should be the only place where PDF or preview output types appear.
- The page-set preview can reuse the preview adapter for single-page thumbnail jobs once this boundary is in place.
