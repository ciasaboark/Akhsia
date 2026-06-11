# Goal 4: Widget Render Contract

## Outcome

Define the shared widget rendering contract that page-layout widgets implement so they can draw themselves from the backend-neutral render context.

This milestone establishes the shape of the widget-level API. The renderer will be able to hand a widget the page and slice context, and the widget will be responsible for drawing itself without knowing whether the output is preview, PDF, or a later editor-backed path.

## Changes Needed

1. Define the widget render interface.
- Add a shared render method or trait surface that page-layout widgets implement.
- Make the method accept the shared render context and any slice context the widget needs.
- Keep the interface focused on drawing behavior, not on output serialization.

2. Separate widget identity from widget drawing.
- Ensure the render contract uses the widget's logical identity and payload, not backend-specific handles.
- Keep the stored page-object model as the source of truth for widget data.
- Avoid pushing preview/PDF-specific details into the widget API.

3. Add widget-specific render dispatch.
- Provide a clean way for the shared renderer to dispatch to the correct widget render implementation.
- Keep the dispatch layer backend-neutral so preview and PDF can both use it.
- Make the dispatch path explicit enough that each widget type can evolve independently.

4. Define the minimal data a widget renderer can rely on.
- Base widgets should receive page target, bounds, page setup, and common render context data.
- Overflow-aware widgets should also receive the slice context from the previous milestone.
- Widgets should not need to rediscover those values from global state or backend adapters.

5. Keep backend output details out of the contract.
- Do not expose Cairo drawing contexts, PDF content streams, GTK surfaces, or raster textures in the widget contract.
- Leave backend-specific drawing primitives to adapter layers below the contract.
- Keep the contract usable by any future output backend.

6. Support a gradual migration path.
- Allow the shared renderer to call into legacy widget-specific drawing helpers while the contract is being introduced.
- Make it possible to port widgets one at a time without blocking the entire renderer on a single ticket.
- Keep the old code paths available until the new contract is wired in and verified.

7. Add contract-level tests.
- Verify the render contract compiles for simple widgets and slice-aware widgets.
- Verify the renderer can dispatch to the correct widget implementation based on widget kind.
- Verify the contract does not require backend-specific objects to be constructed in the caller.

8. Keep the contract stable for later widget migration.
- Do not wire every widget into the contract in this milestone.
- Do not move the preview/PDF backends yet.
- The goal here is to define the interface cleanly enough that later milestones can migrate widgets without redesigning the contract.

## Notes

- The contract should stay backend-neutral and should not encode Cairo or PDF behavior directly.
- The page renderer will own orchestration; widgets will own their own drawing logic.
- This milestone is about the interface boundary, not the full migration of every widget implementation.
