# Ticket: Remove UI shell cleanup warnings

Depends on: None

## Summary

Remove the mechanical Clippy warnings from the top-level UI shell and non-blueprint dialog code. This ticket is limited to unused imports, unused variables, and obvious dead code that is local to the listed files and can be removed without changing the visible UI flow.

This ticket does not touch the Blueprint-generated dialog components yet. Those are split into a separate ticket.

## Current Behavior

The audit reports many warnings in the non-Blueprint UI shell, including unused imports, unused variables, and a handful of dead helpers in dialog orchestration code.

## Desired Behavior

After this ticket is implemented:

- The listed top-level UI files should no longer emit unused-import or unused-variable warnings.
- Any private helper code in those files that is only dead because it has no remaining call sites should be removed.
- The existing dialog and shell behavior must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/ui/mod.rs`
  1. Remove unused imports and local bindings reported by Clippy.
  2. Preserve the UI module exports and initialization path.
  3. Do not change the UI module structure.

- `src/ui/menu_bar.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve menu item behavior and signal wiring.
  3. Do not change menu structure or labels.

- `src/ui/new_report_dialog.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve report-creation behavior and dialog flow.
  3. Do not change prompt-selection logic.

- `src/ui/report_editor/query_tab.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve query-tab behavior and report editing semantics.
  3. Do not change query-tab interactions.

- `src/ui/manage_connections.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve the manage-connections dialog flow.
  3. Do not change user-visible connection management behavior.

- `src/ui/manage_connections/schemas.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve schema-management behavior.
  3. Do not change the schema selection flow.

- `src/ui/manage_connections/sqlite.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve SQLite connection-management behavior.
  3. Do not change SQLite dialog behavior.

- `src/ui/prompt_editor/mod.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve prompt-editor behavior.
  3. Do not change prompt-type selection or validation behavior.

- `src/ui/prompt_runner/mod.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve prompt-runner behavior.
  3. Do not change prompt invocation or submission flow.

- `src/ui/prompt_runner/time.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve prompt time-entry behavior.
  3. Do not change time parsing or selection behavior.

- `src/ui/prompt_runner/picklist.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Preserve picklist prompt behavior.
  3. Do not change list-selection semantics.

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
    - All current non-Blueprint UI behavior.

## Implementation Instructions

1. Remove only the unused imports, unused variables, and clearly dead private helpers reported by Clippy in the listed files.
2. Do not change the dialog flow, menu structure, or prompt behavior.
3. If a symbol is still needed outside the file or module, keep it and move on to the next warning instead of expanding the scope.
4. Leave formatting alone; the final formatting pass is a separate ticket.

## Acceptance Criteria

- [ ] The listed top-level UI files no longer emit unused-import or unused-variable warnings.
- [ ] Any private UI helpers removed by this ticket have no remaining call sites in the repository.
- [ ] The existing UI shell and dialog tests still pass after the cleanup.

## Out of Scope

- Do not change dialog layouts.
- Do not change prompt validation logic.
- Do not change menu labels or actions.
- Do not run rustfmt in this ticket.
- Do not touch Blueprint dialog implementations yet.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted Clippy check:
   `cargo clippy`
   - Expect the command to complete successfully and for the listed top-level UI files to be free of the warnings addressed by this ticket.

2. Run the targeted build check:
   `cargo check`
   - Expect the command to complete successfully.

3. Run the full UI-related test coverage:
   `cargo test`
   - Expect the command to complete successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
