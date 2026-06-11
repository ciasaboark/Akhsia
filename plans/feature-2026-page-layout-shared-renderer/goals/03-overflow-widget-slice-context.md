# Goal 3: Slice Context For Overflow Widgets

## Outcome

Define the render-time slice context for widgets that cannot be drawn as a single page-wide block, especially widgets that paginate horizontally or vertically.

This milestone makes overflow-aware widgets deterministic. The renderer should decide which slice is being drawn, then pass that slice to the widget so the widget can paint the correct subset of its content without re-deriving the page math itself.

## Changes Needed

1. Define a slice-context type for overflow-aware widgets.
- Add a backend-neutral sub-context that describes the active widget slice.
- Include enough information to identify the active continuation page and the widget slice being rendered.
- Keep the slice context separate from the base page render context so simple widgets do not have to care about it.

2. Model both horizontal and vertical slicing.
- Represent the slice in a way that can express column continuation, row continuation, or both.
- Query tables are the primary reason to support this now.
- Keep the model general enough that future overflow widgets can reuse it without redesign.

3. Teach the shared renderer to compute the slice before widget rendering starts.
- The top-level renderer should decide which slice belongs to the current page target.
- The widget should receive the already-resolved slice context rather than discovering it from global state.
- Invalid slice combinations should be rejected before any drawing begins.

4. Add query-table slice resolution helpers.
- Compute the active horizontal column slice for the current page target.
- Compute the active row slice when vertical paging is involved.
- Expose the resolved column and row slices to the query-table widget through the shared slice context.

5. Keep the slice context separate from simple widget rendering.
- Text frames, current-date widgets, lines, and many image cases should not need the overflow slice fields directly.
- The slice context should be optional or nested so non-overflow widgets can ignore it cleanly.
- Only widgets that actually paginate should require the extra data.

6. Add continuation-label and target validation for overflow slices.
- Make sure the slice context matches the page target label that the user sees, such as `1`, `1A`, or `1B`.
- Reject requests for slices that exceed the precomputed continuation range.
- Keep the validation in the shared renderer layer so preview and PDF behave the same way.

7. Add helper constructors or accessors for overflow widgets.
- Provide a helper that turns a render target plus widget metadata into the correct slice context.
- Keep the helper backend-neutral and reusable by preview and PDF.
- Avoid duplicating pagination math in each widget renderer.

8. Add tests for slice assignment and validation.
- Verify that the renderer passes the correct slice context to query tables.
- Verify that invalid slice indexes are rejected before widget rendering.
- Verify that simple widgets can still render without caring about the overflow slice fields.

9. Keep the slice context stable enough for the next milestone.
- Do not implement full widget draw logic here.
- Do not move preview or PDF backends yet.
- The goal is to make overflow widgets, especially query tables, receive the exact slice they should draw.

## Notes

- Query tables are the main driver for this milestone because they need both page continuation and data-slice resolution.
- The slice context should work for both single-page render jobs and async thumbnail rendering jobs.
- The shared renderer should remain the only place that decides which widget slice belongs to which page target.
