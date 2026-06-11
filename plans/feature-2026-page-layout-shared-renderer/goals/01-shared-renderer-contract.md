# Goal 1: Shared Renderer Contract

## Outcome

Define the backend-neutral rendering contract that preview, PDF export, and eventually selected editor paths will use to draw page-layout content consistently.

This goal does not rewrite all widget rendering yet. It establishes the types and boundaries the later tickets will use so the shared renderer can be implemented without guessing at page targets, widget slices, or backend-specific behavior.

## Changes Needed

1. Define a concrete page-render target type.
- Carry the logical page number and continuation/overflow index.
- Derive user-facing labels such as `1`, `1A`, and `1B`.
- Make it impossible for the renderer to guess a slice that does not exist.

2. Define the backend-neutral render context.
- Include the target page slice, page bounds, page setup, report title, assets, attachments, and live query results.
- Keep backend-specific details like Cairo, pdf-writer, and GTK textures out of the contract.
- Ensure both preview and PDF can feed the same context shape.

3. Define the slice-aware widget context.
- Add a way to describe which slice of a multi-page widget is being drawn.
- Support horizontal continuation pages now, with room for future expansion if needed.
- Give complex widgets, especially query tables, enough information to render the correct slice without re-deriving pagination themselves.

4. Define the shared widget render contract.
- Add a render method or trait surface that page-layout widgets implement.
- Let widgets render themselves from the supplied context.
- Keep the contract focused on draw behavior, not on where the output is going.

5. Define the shared page orchestration API.
- Add one top-level renderer entry point that walks the derived render plan in draw order.
- Make it responsible for selecting the correct page target and widget slice.
- Keep backend-specific output adapters outside this orchestration layer.

6. Add render-target validation and lookup helpers.
- Compute all valid page/continuation combinations before any render job starts.
- Reject invalid targets before they reach widget rendering.
- Expose helpers that preview thumbnail jobs and PDF export can both reuse.

7. Add contract-level tests.
- Verify `1`, `1A`, `1B`, etc. are derived correctly.
- Verify invalid continuation targets are rejected.
- Verify the render context contains the fields needed by simple and slice-aware widgets.
- Verify the orchestration layer passes the correct slice to a widget.

## Notes

- This goal is about the contract and orchestration seam, not yet the full migration of every widget.
- The existing preview and PDF paths should remain functional until later tickets wire them to the shared contract.
- The plan should stay merge-safe: main must keep building and existing behavior must remain usable while the new seam is introduced.
