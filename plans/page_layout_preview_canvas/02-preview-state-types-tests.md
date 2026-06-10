# Ticket 02: Preview State Types Tests

## Goal
Add unit tests for the preview state types created in ticket 01.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer_state.rs`

## Tests To Create

Add unit tests in `viewer_state.rs` for:

- `preview_canvas_state_defaults_to_custom_zoom_and_no_selection`
- `preview_page_ref_orders_by_page_set_then_index`
- `preview_zoom_preset_round_trips_between_index_and_label`

## Required Test Behavior

- The default canvas state should contain custom zoom, 100% zoom, zero scroll offsets, no focus, no selection, and no anchor.
- `PreviewPageRefV1` ordering should sort by `page_set_id` and then by `page_index`.
- `PreviewZoomPresetV1` should round-trip through `from_index`, `to_index`, and `label` without ambiguity.

## Acceptance Criteria

- The state types are covered by focused unit tests.
- No other preview shell code needs to change for this ticket.

## Verification

- Run `cargo test ui::workspace::page_layout::renderer::viewer_state`

