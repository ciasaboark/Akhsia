# Ticket: Remove page layout mechanical cleanup warnings

Depends on: None

## Summary

Remove the mechanical Clippy warnings from the page-layout editor and shared page-layout helpers. This ticket is limited to unused imports, unused variables, and obvious dead code that is local to the listed files and can be removed without changing the page-layout behavior.

This ticket covers the non-renderer page-layout code paths. The renderer-specific cleanup is split into a separate ticket.

## Current Behavior

The audit reports many warnings in the page-layout editor and shared helper modules, including unused imports, unused variables, and some dead helpers that no longer have call sites.

## Desired Behavior

After this ticket is implemented:

- The listed page-layout editor and shared helper files should no longer emit unused-import or unused-variable warnings.
- Any private helper code in those files that is only dead because it has no remaining call sites should be removed.
- The page-layout editor behavior must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/ui/workspace/page_layout/common/layout_adapter.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve the current layout-adapter behavior.
  3. Do not change the adapter contract.

- `src/ui/workspace/page_layout/common/query_table.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve the current query-table helper behavior.
  3. Do not change query-table layout semantics.

- `src/ui/workspace/page_layout/common/runtime.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve runtime page-layout behavior.
  3. Do not change the runtime model or its exports.

- `src/ui/workspace/page_layout/common/text_layout.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve the current text-layout behavior.
  3. Do not change text-measurement semantics.

- `src/ui/workspace/page_layout/editor/mod.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve editor orchestration and event wiring.
  3. Do not change page-layout editor behavior.

- `src/ui/workspace/page_layout/editor/canvas.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve canvas interaction behavior.
  3. Do not change drag/selection semantics.

- `src/ui/workspace/page_layout/editor/geometry_controls.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve geometry-control behavior.
  3. Do not change resize or snap behavior.

- `src/ui/workspace/page_layout/editor/input.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve page-layout input behavior.
  3. Do not change warning-window logic that is still in use.

- `src/ui/workspace/page_layout/editor/inspector.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve inspector behavior.
  3. Do not change inspector rendering semantics.

- `src/ui/workspace/page_layout/editor/interaction.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve interaction behavior.
  3. Do not change pointer/selection semantics.

- `src/ui/workspace/page_layout/editor/page_sets/conversion_dialog.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve conversion-dialog behavior.
  3. Do not change conversion dialog UX.

- `src/ui/workspace/page_layout/editor/page_sets/page_set_editor.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve page-set editor behavior.
  3. Do not change page-set editing semantics.

- `src/ui/workspace/page_layout/editor/widget_tree.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve widget-tree behavior.
  3. Do not change tree traversal semantics.

- `src/ui/workspace/page_layout/editor/widgets/current_date.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve current-date widget behavior.
  3. Do not change date-widget interaction logic.

- `src/ui/workspace/page_layout/editor/widgets/query_table/child.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve query-table child behavior.
  3. Do not change child widget layout semantics.

- `src/ui/workspace/page_layout/editor/widgets/query_table/controls.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve query-table control behavior.
  3. Do not change control semantics.

- `src/ui/workspace/page_layout/editor/widgets/query_table/inspector.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve query-table inspector behavior.
  3. Do not change inspector control semantics.

- `src/ui/workspace/page_layout/editor/widgets/text.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve text widget behavior.
  3. Do not change text-field semantics.

- `src/ui/workspace/page_layout/editor/widgets/watermark.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve watermark widget behavior.
  3. Do not change watermark selection semantics.

- `src/ui/workspace/page_layout/editor/windows/image_source_wizard.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve image-source wizard behavior.
  3. Do not change image-source selection flow.

- `src/ui/workspace/page_layout/editor/page_sets/browser.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve page-set browser behavior.
  3. Do not change browser navigation semantics.

- `src/ui/workspace/page_layout/editor/page_sets/details.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve page-set details behavior.
  3. Do not change page-size or unit selection behavior.

### Types, Classes, and Functions

None.

### Tests

#### Update

- Test file: `None`
  - Existing test name: `None`
  - New test name: `None`
  - Test type: other
  - Required changes:
    1. No test source changes are expected for this mechanical cleanup ticket.
  - Expect:
    - The code should continue to compile and the existing tests should continue to pass.
  - Existing behavior to preserve:
    - All current page-layout editor behavior.

## Implementation Instructions

1. Remove only the unused imports, unused variables, and clearly dead private helpers reported by Clippy in the listed files.
2. Do not change the editor architecture, page-layout model, or any runtime behavior.
3. If a symbol is still needed outside the file or module, keep it and move on to the next warning instead of expanding the scope.
4. Leave formatting alone; the final formatting pass is a separate ticket.

## Acceptance Criteria

- [ ] The listed page-layout editor and helper files no longer emit unused-import or unused-variable warnings.
- [ ] Any private page-layout helpers removed by this ticket have no remaining call sites in the repository.
- [ ] The existing page-layout editor tests still pass after the cleanup.

## Out of Scope

- Do not change renderer code.
- Do not change page-layout data formats.
- Do not change the user-facing page-layout feature set.
- Do not run rustfmt in this ticket.
- Do not touch structural API-shape warnings yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted Clippy check:
   `cargo clippy`
   - Expect the command to complete successfully and for the listed page-layout editor/helper files to be free of the warnings addressed by this ticket.

2. Run the targeted build check:
   `cargo check`
   - Expect the command to complete successfully.

3. Run the page-layout test coverage:
   `cargo test`
   - Expect the command to complete successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
