# Ticket 20: Honor top-aligned scrolling in the preview viewport helper

## Goal

Make the preview viewport helper honor the `align_top` flag so keyboard navigation and focus restoration can choose between minimal scrolling and top-aligned scrolling.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer_viewport.rs`
- Update tests in `src/ui/workspace/page_layout/renderer/viewer_viewport.rs`

## Required Types And Functions

Update `compute_scroll_target(...)` so that:

- when `align_top` is `false`, the function keeps the current minimal-scroll behavior
- when `align_top` is `true`, the function moves the viewport so the top edge of the requested widget is aligned to the top of the viewport whenever that widget fits vertically inside the viewport
- the horizontal logic must stay unchanged

Update `scroll_page_into_view(...)` so it continues to pass the caller-provided `align_top` flag into `compute_scroll_target(...)`.

Remove `scroll_page_set_into_view(...)` if it is still unused after the helper update. Do not add a replacement call site in this ticket.

## Tests To Add Or Update

Update the existing `compute_scroll_target_keeps_widget_visible_when_partially_hidden` test so it verifies the `align_top = false` behavior only.

Add a new test named:

- `compute_scroll_target_aligns_widget_to_top_when_align_top_is_true`

This test must verify that when a widget is partially hidden below the viewport and `align_top` is `true`, the returned vertical target is the widget's top edge instead of the minimal-scroll bottom edge.

Keep the existing boundary tests for oversized widgets and fully visible widgets.

## Verification

Run:

- `cargo build`
- `cargo test ui::workspace::page_layout::renderer::viewer_viewport`
