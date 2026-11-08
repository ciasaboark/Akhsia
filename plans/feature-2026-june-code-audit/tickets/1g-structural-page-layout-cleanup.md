# Ticket: Refactor structural page layout warnings

Depends on: `tickets/1d-page-layout-mechanical-cleanup.md`, `tickets/1e-page-layout-renderer-cleanup.md`

## Summary

Address the remaining structural Clippy warnings in the page-layout editor, shared page-layout state, and renderer orchestration code. This ticket covers warnings that are not simple import or variable cleanup, including excessive function-argument counts, very complex type signatures, and helper APIs that are only dead because the architecture has moved on.

This ticket is intentionally separate from the mechanical cleanup tickets. It may introduce small helper structs or type aliases where needed, but it must preserve the current page-layout behavior.

## Current Behavior

The fresh audit run still reports structural warnings in the page-layout code:

- several functions take too many arguments
- several shared/page-layout types and callback signatures are very complex
- some page-layout helper APIs are now obsolete and should be removed or narrowed

## Desired Behavior

After this ticket is implemented:

- The listed page-layout files should no longer emit the structural warnings this ticket targets.
- Any helper APIs that are only dead because the page-layout architecture no longer uses them should be removed.
- The page-layout editor and renderer behavior must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/state/report_layout.rs`
  1. Remove the dead page-layout helper APIs reported by Clippy only if they have no remaining call sites in the repository.
  2. Preserve the report-layout data model.
  3. Do not change report layout serialization or stored data semantics.

- `src/ui/workspace/page_layout/mod.rs`
  1. Reduce the very-complex-type warning by factoring the relevant page-layout orchestration type into a small private type alias or helper struct.
  2. Preserve page-layout module wiring.
  3. Do not change the page-layout module API unless required to remove the warning.

- `src/ui/workspace/page_layout/common/query_table_matching.rs`
  1. Reduce the very-complex-type warning by factoring the matching state into a small private type alias or helper struct.
  2. Preserve query-table matching behavior.
  3. Do not change query-matching semantics.

- `src/ui/workspace/page_layout/editor/mod.rs`
  1. Reduce the argument-count and type-complexity warnings by grouping related state into private helper types.
  2. Preserve page-layout editor orchestration.
  3. Do not change editor event handling or layout behavior.

- `src/ui/workspace/page_layout/editor/canvas.rs`
  1. Reduce the argument-count warning by grouping related canvas inputs into a private context type.
  2. Preserve canvas behavior.
  3. Do not change drag, selection, or snap semantics.

- `src/ui/workspace/page_layout/editor/geometry_controls.rs`
  1. Reduce the argument-count warning by grouping related geometry inputs into a private context type.
  2. Preserve geometry-control behavior.
  3. Do not change resize or snap semantics.

- `src/ui/workspace/page_layout/editor/input.rs`
  1. Reduce the argument-count warnings by grouping related warning-window and input callbacks into a private context type.
  2. Preserve page-layout input behavior.
  3. Do not change any validation semantics.

- `src/ui/workspace/page_layout/editor/inspector.rs`
  1. Reduce the argument-count warnings by grouping related inspector state into a private context type.
  2. Preserve inspector behavior.
  3. Do not change the page-inspector semantics.

- `src/ui/workspace/page_layout/editor/interaction.rs`
  1. Reduce the very-complex-type warning by factoring the interaction state into a private type alias or helper struct.
  2. Preserve interaction behavior.
  3. Do not change pointer/selection semantics.

- `src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs`
  1. Reduce the argument-count warning by grouping the dialog state into a private context type.
  2. Preserve conversion-dialog behavior.
  3. Do not change conversion selection semantics.

- `src/ui/workspace/page_layout/editor/page_sets/page_set_editor.rs`
  1. Reduce the argument-count warnings by grouping the editor state into a private context type.
  2. Preserve page-set editor behavior.
  3. Do not change page-set editing semantics.

- `src/ui/workspace/page_layout/editor/widget_tree.rs`
  1. Reduce the argument-count warnings by grouping widget-tree state into a private context type.
  2. Preserve widget-tree behavior.
  3. Do not change tree traversal semantics.

- `src/ui/workspace/page_layout/editor/widgets/current_date.rs`
  1. Reduce the argument-count warnings by grouping current-date widget state into a private context type.
  2. Preserve current-date widget behavior.
  3. Do not change date widget interaction semantics.

- `src/ui/workspace/page_layout/editor/widgets/query_table/child.rs`
  1. Reduce the argument-count warning by grouping child-widget state into a private context type.
  2. Preserve query-table child behavior.
  3. Do not change child widget layout semantics.

- `src/ui/workspace/page_layout/editor/widgets/query_table/controls.rs`
  1. Reduce the argument-count warning by grouping control state into a private context type.
  2. Preserve query-table control behavior.
  3. Do not change control semantics.

- `src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs`
  1. Reduce the argument-count warnings by grouping inspector state into a private context type.
  2. Preserve query-table inspector behavior.
  3. Do not change inspector behavior.

- `src/ui/workspace/page_layout/editor/widgets/text.rs`
  1. Reduce the argument-count warnings by grouping text-widget state into a private context type.
  2. Preserve text-widget behavior.
  3. Do not change text editing semantics.

- `src/ui/workspace/page_layout/editor/widgets/watermark.rs`
  1. Reduce the argument-count warnings by grouping watermark-widget state into a private context type.
  2. Preserve watermark-widget behavior.
  3. Do not change watermark semantics.

- `src/ui/workspace/page_layout/editor/windows/image_source_wizard.rs`
  1. Reduce the argument-count warning by grouping the wizard state into a private context type.
  2. Preserve image-source wizard behavior.
  3. Do not change image-source selection flow.

- `src/ui/workspace/page_layout/renderer/page_renderer.rs`
  1. Reduce the very-complex-type warning by factoring renderer state into a small private type alias or helper struct.
  2. Preserve page-rendering behavior.
  3. Do not change render ordering or scheduling.

- `src/ui/workspace/page_layout/renderer/preview.rs`
  1. Reduce the argument-count warning by grouping preview inputs into a private context type.
  2. Preserve preview rendering behavior.
  3. Do not change preview semantics.

- `src/ui/workspace/page_layout/renderer/render_plan.rs`
  1. Reduce the very-complex-type warning by factoring plan state into a small private type alias or helper struct.
  2. Preserve render-plan behavior.
  3. Do not change plan generation semantics.

- `src/ui/workspace/page_layout/renderer/render_result.rs`
  1. Reduce the very-complex-type warning by factoring result state into a small private type alias or helper struct.
  2. Preserve render-result behavior.
  3. Do not change result ordering or labels.

- `src/ui/workspace/page_layout/renderer/render_target.rs`
  1. Remove any dead helper APIs reported by Clippy if they have no remaining call sites in the repository.
  2. Preserve render-target behavior.
  3. Do not change target validation semantics for live code.

- `src/ui/workspace/page_layout/renderer/viewer.rs`
  1. Reduce the argument-count warnings by grouping viewer state into a private context type.
  2. Preserve viewer behavior.
  3. Do not change viewer interactions.

- `src/ui/workspace/page_layout/renderer/viewer_viewport.rs`
  1. Reduce the argument-count warning by grouping viewport state into a private context type.
  2. Preserve viewport behavior.
  3. Do not change scroll and zoom semantics.

- `src/ui/workspace/page_layout/renderer/viewer_zoom.rs`
  1. Reduce the argument-count warning by grouping zoom state into a private context type.
  2. Preserve zoom behavior.
  3. Do not change zoom-level calculations.

- `src/ui/workspace/page_layout/table/minimap/tiles/table.rs`
  1. Reduce the argument-count warning by grouping minimap state into a private context type.
  2. Preserve minimap behavior.
  3. Do not change table preview semantics.

### Types, Classes, and Functions

#### Create

- `PageLayoutEditorContext` in `src/ui/workspace/page_layout/editor/mod.rs`
  - Kind: private helper struct
  - Signature: `struct PageLayoutEditorContext { ... }`
  - Visibility/export: not exported
  - Behavior:
    - Bundle the editor state that currently causes the argument-count warnings.
    - Keep the fields private to the module.

- `PageLayoutRendererContext` in `src/ui/workspace/page_layout/renderer/page_renderer.rs`
  - Kind: private helper struct
  - Signature: `struct PageLayoutRendererContext { ... }`
  - Visibility/export: not exported
  - Behavior:
    - Bundle the renderer state that currently causes the complex-type warnings.
    - Keep the fields private to the module.

### Tests

#### Update

- Test file: `None`
  - Existing test name: `None`
  - New test name: `None`
  - Test type: other
  - Required changes:
    1. No test source changes are expected for this structural cleanup ticket.
  - Expect:
    - The code should continue to compile and the existing tests should continue to pass.
  - Existing behavior to preserve:
    - All current page-layout behavior.

## Implementation Instructions

1. Reduce the argument-count and type-complexity warnings in the listed files by introducing small private helper structs or type aliases where that is enough to remove the warning.
2. Remove dead helper APIs only when the audit warning shows there are no remaining call sites in the repository.
3. Keep the page-layout editor and renderer behavior unchanged.
4. If a warning can only be eliminated by changing the public API in a way that breaks existing callers, stop and notify the user instead of widening the scope.

## Acceptance Criteria

- [ ] The listed page-layout structural files no longer emit the targeted argument-count or complex-type warnings.
- [ ] Any dead helper APIs removed by this ticket have no remaining call sites in the repository.
- [ ] The existing page-layout tests still pass after the refactor.

## Out of Scope

- Do not change non-page-layout UI code.
- Do not change render output formats.
- Do not change dialog layouts.
- Do not run rustfmt in this ticket.
- Do not alter behavior that is unrelated to the warning families listed above.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted Clippy check:
   `cargo clippy`
   - Expect the command to complete successfully and for the listed page-layout structural files to be free of the warnings addressed by this ticket.

2. Run the targeted build check:
   `cargo check`
   - Expect the command to complete successfully.

3. Run the page-layout test coverage:
   `cargo test`
   - Expect the command to complete successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
