# Goal 2: Backend-Neutral Render Context

## Outcome

Define the shared render context that every widget renderer receives, so preview, PDF export, and any later editor reuse all draw from the same backend-neutral inputs.

This milestone makes the shared render seam practical. It does not add backend-specific drawing code yet, but it does make the data passed into that code complete, explicit, and stable enough for the later widget-render tickets.

## Changes Needed

1. Define the shared render-context type.
- Add one backend-neutral context struct that every widget renderer receives.
- Include the values common to all widgets: page target, page role, page bounds, page setup, report title, assets, attachments, and live query results.
- Keep Cairo, PDF, GTK textures, and other output-specific details out of the type.

2. Split the context into base page data and widget-specific data.
- Separate what every widget needs from what only some widgets need.
- The base page data should cover the current page target, page number label, page bounds, and page setup.
- Widget-specific payloads should be optional or nested so simple widgets do not have to care about query-table or image-specific fields.

3. Add a page-target descriptor and make the context carry it.
- Represent the render target as a concrete page identity, not just an index.
- Include the logical page number and continuation offset, so the renderer can address pages like `1`, `1A`, and `1B`.
- Make this the primary way widgets know which page slice they are drawing.

4. Add a page-slice descriptor for continuation-aware widgets.
- Add a context field that describes the current slice of a multi-page widget.
- For query tables, this should identify which horizontal continuation slice is active.
- Keep this descriptor backend-neutral and independent of preview/PDF output mechanics.

5. Add accessors or helper constructors for the context.
- Provide small helper functions for building the context from a render plan and a concrete page target.
- Provide helpers for common fields so later widgets do not need to duplicate page-label or slice resolution logic.
- Keep these helpers in the shared renderer layer, not inside preview/PDF backend code.

6. Thread the context through the existing render-plan flow.
- Update the shared page orchestration layer so it can build and pass the context to each widget.
- Make the orchestration layer responsible for selecting the correct page target and slice before any widget draws.
- Keep the orchestration layer backend-neutral.

7. Define query-result access in the context.
- Expose live query results by query name, since query tables need to fetch their body rows from that mapping.
- Keep the access shape consistent with the current render-plan data so the later query-table ticket can use it directly.
- Avoid baking query-table pagination logic into the context itself; it should only provide the inputs.

8. Add image and attachment access in the context.
- Expose embedded assets, attachments, and linked-file resolution inputs in the same context object.
- Keep the data available for image widgets without forcing the renderer to know where the bytes came from.
- Leave decoding and backend output conversion to later adapter layers.

9. Add tests for the context shape and constructors.
- Verify the context carries the expected page-target and slice information.
- Verify the context exposes query results, assets, attachments, and page setup correctly.
- Verify the helpers can build a context for both a primary page and a continuation page.

10. Keep the context stable enough for the next milestone.
- Do not add widget-specific draw behavior yet.
- Do not introduce backend adapters in this milestone.
- The goal here is to make the shared context complete enough that the widget render contract can consume it cleanly in the next milestone.

## Notes

- This milestone is about making the shared render inputs explicit, not yet about changing how widgets paint.
- The existing preview and PDF code paths should remain functional while this context layer is introduced.
- The eventual shared widget renderer should consume this context directly without needing backend-specific data shape changes.
