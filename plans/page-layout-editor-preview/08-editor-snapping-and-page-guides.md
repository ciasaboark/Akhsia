# 08 Editor Snapping and Page Guides

Expected end state: `cargo build` should pass. The new tests in this file
should pass.

This ticket adds the editor-behavior toolbar controls, margin guides, grid
overlay, and mouse snapping rules for the page-set editor.

## Files To Modify

- `src/ui/workspace/page/mod.rs`
- `src/ui/workspace/page/editor.rs`
- `docs/page-layout-editor-preview.md` only if the snap behavior needs a short
  behavior note after the code changes land

## Exact Changes

- [x] Add a behavior toolbar to the page-set editor header row.
  - The toolbar belongs in the top bar where the old `Add Page Set` button
    currently lives.
  - The toolbar is for editor behavior toggles, not widget property editing.
- [x] Add these icon toggles to the top bar:
  - snap to grid
  - snap to nearby objects
  - snap to margins
  - show or hide the grid overlay
- [x] Use icon buttons with active/inactive toggle styling.
  - The active state should be visually obvious when a toggle is on.
  - Keep widget property controls in the right sidebar.
- [x] Remove the old font family / size / bold / italic / underline toolbar
  from the page-set editor chrome once the right sidebar owns widget property
  editing.
- [x] Draw margin gutter markers using thin right-angle corner guides.
  - The markers should align to the page margins.
  - The guides may extend into the margin area as long as the page origin stays
    snap-targetable.
- [x] Draw a grid overlay when the grid toggle is enabled.
  - The grid spacing must match the current snap increment.
  - The grid must originate from the top-left margin corner, not the page
    image origin.
  - The grid may render through the margin area.
- [x] Add mouse-only snapping helpers for moving and resizing page widgets.
  - Keyboard entry in the right sidebar must continue to use exact values with
    no snapping.
  - Snap logic only applies while the user is dragging a mouse handle or a
    widget with the cursor.
- [x] Use these snap increments:
  - metric page sizes: `1 mm`
  - US page sizes: `1/8 inch`
- [x] Make snap-to-nearby-objects use a slightly larger tolerance than the
  normal grid snap tolerance.
- [x] Make snap-to-margins use a larger resistance band than either grid or
  object snapping.
  - When the cursor approaches a margin from the inside of the page, snap when
    it is within `3 mm`.
  - If the user keeps dragging past the margin, continue pulling the handle
    back to the margin line up to `5 mm` away.
  - Apply the same idea to resizing so the user does not overshoot the margin
    while dragging a resize handle.
- [x] Keep the snap logic local to editor drag and resize helpers.
  - Do not change saved layout values when the user has typed an exact numeric
    value.
  - Do not change report storage or the page widget model in this ticket.

## Tests To Add

In `src/ui/workspace/page/editor.rs` or a nearby helper module, add
`#[cfg(test)] mod tests`.

Add test `grid_snap_uses_metric_and_us_page_increments`:

- [x] Build one metric page setup and one US page setup.
- [x] Call the grid-snap helper for each setup.
- [x] Assert metric pages snap at `1 mm`.
- [x] Assert US pages snap at `1/8 inch`.

Add test `object_snap_uses_larger_tolerance_than_grid_snap`:

- [x] Build one drag geometry near an object edge.
- [x] Call the grid-snap helper and the object-snap helper.
- [x] Assert object snapping engages from farther away than grid snapping.

Add test `margin_snap_has_inside_and_outside_resistance`:

- [x] Build a drag geometry that approaches a page margin from inside the
  page.
- [x] Assert the cursor snaps to the margin within `3 mm`.
- [x] Move the same geometry farther past the margin.
- [x] Assert the handle continues to snap back until `5 mm` past the line.

Add test `grid_overlay_origin_is_the_page_margin_corner`:

- [x] Build one page setup with margins.
- [x] Derive the grid lines for that page.
- [x] Assert the first grid line starts at the top-left margin corner.
- [x] Assert the overlay can still render through the margin area.

Add test `typed_values_bypass_mouse_snap_helpers`:

- [x] Apply a typed numeric coordinate or size through the inspector helper.
- [x] Assert the exact typed value is preserved.
- [x] Assert no snap helper changes the value on write.

## Checks

- [x] Run `cargo build`.
- [x] Run `cargo test`.
