# Goal 8: Shared Render Result Shape

## Outcome

Define the shared render result shape that represents one completed render target and can be reused for full-plan iteration, one-page rendering, and async thumbnail generation.

This milestone makes the renderer's output explicit. The shared renderer should be able to hand back a concrete page result that preview, PDF, and async page-set jobs can all consume without each backend inventing its own page descriptor.

## Changes Needed

1. Define a concrete render-result type.
- Add a backend-neutral result struct or page descriptor for one rendered page target.
- Include the information callers need to identify the rendered target and consume the output.
- Keep the type independent of PDF bytes, Cairo surfaces, or GTK textures.

2. Include the render target identity in the result.
- Store the logical page number and continuation index in the result shape.
- Preserve the user-facing page label, such as `1`, `1A`, or `1B`.
- Make it possible to trace a result back to the original render target.

3. Include the rendered page metadata in the result.
- Carry the page bounds, page setup, and widget slice information that produced the result.
- Keep enough metadata for preview and PDF adapters to interpret the result consistently.
- Avoid embedding backend-specific output objects into the base result type.

4. Make the result shape usable for one-page rendering.
- Allow the renderer to return exactly one page target without requiring a full document pass.
- Make the shape suitable for async thumbnail jobs that render pages independently.
- Keep the single-page result stable enough that the preview shell can cache or replace it later.

5. Make the result shape usable for full-plan iteration.
- Allow a collection of render results to represent the whole derived plan.
- Keep the per-target shape identical whether the renderer is called once or many times.
- Make full-plan iteration a simple aggregation of single-target results.

6. Add optional backend output slots if needed.
- If the implementation needs to attach preview imagery or PDF output metadata, keep that optional and backend-specific.
- Do not make the core result depend on those backend-specific attachments.
- Keep the base result shape portable between preview and PDF code paths.

7. Add helper constructors or accessors for the result shape.
- Provide helpers for building one render result from a target and the shared orchestration output.
- Provide accessors for target identity and page metadata so later code does not need to inspect internals directly.
- Keep the helpers backend-neutral.

8. Add tests for the result shape.
- Verify one rendered target produces the expected result metadata.
- Verify a collection of results can represent the full plan in order.
- Verify the shape supports single-page and multi-page consumption without changing the type itself.

9. Keep the result shape stable for the adapter milestone.
- Do not bake PDF serialization or preview rasterization into this type.
- Keep it as the shared “what was rendered” answer, not the backend-specific output payload.
- Let the adapter boundary decide how to convert the shared result into final bytes or imagery.

## Notes

- This milestone is especially important for asynchronous thumbnail rendering in the page-set preview.
- The shared result should be the same whether the renderer was asked for one page or the whole plan.
- The adapter layer can attach backend-specific output later, but the base result should remain portable and simple.
