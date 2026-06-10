# Ticket 01: Preview State Types Implementation

## Goal
Create the preview state types for the renderer preview shell and move the zoom preset/state definitions out of `viewer.rs`.

## Files To Change

- Create `src/ui/workspace/page_layout/renderer/viewer_state.rs`
- Modify `src/ui/workspace/page_layout/renderer/mod.rs`
- Modify `src/ui/workspace/page_layout/renderer/viewer.rs`

## Required Types

Create these `pub(crate)` types in `viewer_state.rs`:

- `PreviewPageRefV1`
  - Fields:
    - `page_set_id: String`
    - `page_index: usize`
  - Derives:
    - `Clone`
    - `Debug`
    - `PartialEq`
    - `Eq`
    - `PartialOrd`
    - `Ord`
    - `Hash`
- `PreviewZoomPresetV1`
  - Variants:
    - `Custom`
    - `FitWidth`
    - `FitPage`
    - `FitSet`
- `PreviewViewportStateV1`
  - Fields:
    - `zoom_preset: PreviewZoomPresetV1`
    - `custom_zoom_percent: f64`
    - `scroll_x: f64`
    - `scroll_y: f64`
- `PreviewSelectionStateV1`
  - Fields:
    - `focused_page: Option<PreviewPageRefV1>`
    - `selected_pages: BTreeSet<PreviewPageRefV1>`
    - `selection_anchor: Option<PreviewPageRefV1>`
- `PreviewCanvasStateV1`
  - Fields:
    - `viewport: PreviewViewportStateV1`
    - `selection: PreviewSelectionStateV1`

## Required Methods

Implement these methods in `viewer_state.rs`:

- `PreviewPageRefV1::new(page_set_id: impl Into<String>, page_index: usize) -> Self`
- `PreviewZoomPresetV1::label(self) -> &'static str`
- `PreviewZoomPresetV1::from_index(index: u32) -> Self`
- `PreviewZoomPresetV1::to_index(self) -> u32`
- `PreviewViewportStateV1::default() -> Self`
- `PreviewSelectionStateV1::default() -> Self`
- `PreviewCanvasStateV1::default() -> Self`
- `PreviewCanvasStateV1::new() -> Self`

The default viewport should start in custom zoom mode with a 100% zoom value and zero scroll offsets.

## Required Code Moves

- Move the zoom preset enum and zoom state out of `viewer.rs` into `viewer_state.rs`.
- Keep the preview behavior the same in this ticket; do not change zoom behavior yet.
- Update `viewer.rs` to import and use the new state types.

## Acceptance Criteria

- `viewer.rs` no longer defines the zoom preset/state types locally.
- The new state types are used by the preview shell.
- The code still compiles after the move.

## Verification

- Run `cargo build`

