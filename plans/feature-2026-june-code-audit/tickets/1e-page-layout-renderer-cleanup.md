# Ticket: Remove page layout renderer cleanup warnings

Depends on: None

## Summary

Remove the mechanical Clippy warnings from the page-layout renderer modules. This ticket is limited to unused imports, unused variables, and obvious dead code that is local to the listed files and can be removed without changing rendering behavior.

This ticket only covers the renderer-specific cleanup. The page-layout editor and shared helpers are handled in a separate ticket.

## Current Behavior

The audit reports many warnings in the page-layout renderer, including unused imports, unused variables, and dead helpers in the preview/PDF/viewer paths.

## Desired Behavior

After this ticket is implemented:

- The listed renderer files should no longer emit unused-import or unused-variable warnings.
- Any private helper code in those files that is only dead because it has no remaining call sites should be removed.
- The page-layout renderer behavior must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/ui/workspace/page_layout/renderer/mod.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve the renderer module exports and wiring.
  3. Do not change renderer initialization behavior.

- `src/ui/workspace/page_layout/renderer/page_renderer.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve page-rendering behavior.
  3. Do not change render scheduling or ordering.

- `src/ui/workspace/page_layout/renderer/pdf.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve PDF export behavior.
  3. Do not change PDF output semantics.

- `src/ui/workspace/page_layout/renderer/preview.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve preview rendering behavior.
  3. Do not change preview drawing semantics.

- `src/ui/workspace/page_layout/renderer/render_plan.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve render-plan behavior.
  3. Do not change render-plan ordering or labels.

- `src/ui/workspace/page_layout/renderer/render_result.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve render-result behavior.
  3. Do not change render-result data flow.

- `src/ui/workspace/page_layout/renderer/render_target.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve render-target behavior.
  3. Do not change target validation semantics.

- `src/ui/workspace/page_layout/renderer/viewer.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve viewer behavior.
  3. Do not change viewer interactions.

- `src/ui/workspace/page_layout/renderer/viewer_viewport.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve viewport behavior.
  3. Do not change scroll/zoom semantics.

- `src/ui/workspace/page_layout/renderer/viewer_zoom.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve zoom behavior.
  3. Do not change zoom-level calculations.

- `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve widget-dispatch behavior.
  3. Do not change renderer dispatch semantics.

- `src/ui/workspace/page_layout/renderer/widget_render_contract.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve the render-contract behavior.
  3. Do not change widget contract semantics.

- `src/ui/workspace/page_layout/renderer/tests.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve renderer test coverage.
  3. Do not change existing assertions unless they are tied to removing dead helpers.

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
    - All current page-layout renderer behavior.

## Implementation Instructions

1. Remove only the unused imports, unused variables, and clearly dead private helpers reported by Clippy in the listed files.
2. Do not change the renderer architecture, output formats, or render scheduling.
3. If a symbol is still needed outside the file or module, keep it and move on to the next warning instead of expanding the scope.
4. Leave formatting alone; the final formatting pass is a separate ticket.

## Acceptance Criteria

- [ ] The listed page-layout renderer files no longer emit unused-import or unused-variable warnings.
- [ ] Any private renderer helpers removed by this ticket have no remaining call sites in the repository.
- [ ] The existing renderer tests still pass after the cleanup.

## Out of Scope

- Do not change page-layout editor code.
- Do not change render output formats.
- Do not change the visible page-layout feature set.
- Do not run rustfmt in this ticket.
- Do not touch structural API-shape warnings yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted Clippy check:
   `cargo clippy`
   - Expect the command to complete successfully and for the listed renderer files to be free of the warnings addressed by this ticket.

2. Run the targeted build check:
   `cargo check`
   - Expect the command to complete successfully.

3. Run the renderer test coverage:
   `cargo test`
   - Expect the command to complete successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
