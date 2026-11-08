# Ticket: Remove backend and core cleanup warnings

Depends on: None

## Summary

Remove the mechanical Clippy warnings from the backend, runtime, and shared state modules. This ticket is limited to unused imports, unused variables, and obvious dead code that is local to the listed files and can be removed without changing the application behavior.

The goal is to make the core non-UI Rust modules quieter before the more structural cleanup tickets run.

## Current Behavior

The fresh audit run reports many backend and shared-module warnings in the core runtime path, including unused imports, unused local variables, and private helpers or fields that are no longer referenced.

## Desired Behavior

After this ticket is implemented:

- The listed backend and shared files should no longer emit unused-import or unused-variable warnings.
- Any private helper code in those files that is only dead because it has no remaining call sites should be removed.
- Runtime behavior, persistence behavior, and query execution behavior must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Remove unused imports and local bindings reported by Clippy.
  2. Remove any dead private helpers only if they have no remaining call sites in the repository.
  3. Preserve the current application flow and message handling.

- `src/app_settings.rs`
  1. Remove the Clippy-reported dead code or unused implementation detail.
  2. Keep the current settings serialization behavior intact.
  3. Preserve the existing public settings API shape unless the warning can be resolved without changing it.

- `src/export/dialog.rs`
  1. Remove unused imports and local variables reported by Clippy.
  2. Keep the export dialog flow and result handling unchanged.
  3. Do not change the dialog UX in this cleanup ticket.

- `src/query_execution/batch.rs`
  1. Remove unused imports, variables, or dead private helpers reported by Clippy.
  2. Keep batch assembly and execution behavior unchanged.
  3. Do not alter the public batch model semantics.

- `src/query_execution/connection_manager.rs`
  1. Remove unused imports, variables, or dead private helpers reported by Clippy.
  2. Preserve the current queueing and gate-state logic.
  3. Do not change the connection-manager state machine in this ticket.

- `src/query_execution/mod.rs`
  1. Remove unused imports and dead private helper code reported by Clippy.
  2. Keep the module exports and call paths intact.
  3. Do not change query execution behavior.

- `src/query_execution/odbc.rs`
  1. Remove unused imports, variables, or dead private helpers reported by Clippy.
  2. Preserve the existing ODBC execution behavior.
  3. Do not modify the ODBC API surface except to eliminate the warning.

- `src/report_storage.rs`
  1. Remove unused imports, variables, and dead private helpers reported by Clippy.
  2. Keep report serialization and deserialization behavior unchanged.
  3. Do not alter the stored-report format.

- `src/state/mod.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve the current state-module exports.
  3. Do not change the shape of the state types.

- `src/state/open_report_state.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve the current open-report state behavior.
  3. Do not change report-opening behavior.

- `src/state/app_state.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve application state semantics.
  3. Do not change how app state is serialized or read.

- `src/state/conditional_formatting.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve the conditional-formatting behavior that is still used.
  3. Do not change the semantics of any active formatting rules.

- `src/state/default_page_report.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve the default-page-report behavior.
  3. Do not change the page-report data model.

- `src/state/execution_state.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve execution-state transitions and helper behavior.
  3. Do not change any state transition semantics.

- `src/state/value_formatting.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve the current formatting rules.
  3. Do not change the output of any formatting function that is still used.

- `src/image_support.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve the current image-loading and validation behavior.
  3. Do not change image decoding semantics.

- `src/akh_wrapper/checksum.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve checksum calculation behavior.
  3. Do not change checksum formats or output values.

- `src/akh_wrapper/types.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve the existing type definitions that are still in use.
  3. Do not change wire-format or storage types.

- `src/sql_completion/mod.rs`
  1. Remove unused imports and dead private helpers reported by Clippy.
  2. Preserve the SQL completion behavior.
  3. Do not change the completion API shape.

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
    - All current backend and storage behavior.

## Implementation Instructions

1. Remove only the unused imports, unused variables, and clearly dead private helpers reported by Clippy in the listed files.
2. Do not change serialization formats, query execution behavior, or the public semantics of the backend modules.
3. If a symbol is still needed outside the file or module, keep it and move on to the next warning instead of expanding the scope.
4. Leave formatting alone; the final formatting pass is a separate ticket.

## Acceptance Criteria

- [ ] The listed backend and core files no longer emit unused-import or unused-variable warnings.
- [ ] Any private backend helpers removed by this ticket have no remaining call sites in the repository.
- [ ] The backend and shared-state test suite still passes after the cleanup.

## Out of Scope

- Do not change report storage formats.
- Do not change query execution semantics.
- Do not add new features.
- Do not run rustfmt in this ticket.
- Do not touch UI dialogs or page-layout code.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted Clippy check:
   `cargo clippy`
   - Expect the command to complete successfully and for the listed backend/core files to be free of the warnings addressed by this ticket.

2. Run the targeted build check:
   `cargo check`
   - Expect the command to complete successfully.

3. Run the full test suite:
   `cargo test`
   - Expect the command to complete successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
