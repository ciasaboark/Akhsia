# Ticket: 1a-audit-code-smell

Depends on: None

## Summary

Run multiple Rust code quality tools to audit the project for code smell, anti-patterns, and potential issues. Each tool's output should be saved to a findings file for later review and action.

## Current Behavior

No code quality audit has been performed yet. There is no record of code smell or issues discovered in the codebase.

## Desired Behavior

Run the following tools and save their output to `findings.md` in the plan folder:

1. **`cargo clippy`** — Run with all default lints and save output to `findings.md`
2. **`cargo fmt --check`** — Check formatting and save output to `findings.md`
3. **`cargo check`** — Verify compilation and save output to `findings.md`
4. **`cargo doc --no-deps`** — Generate documentation and save output to `findings.md`
5. **`cargo audit`** — Check for security vulnerabilities and save output to `findings.md`

Each tool's output should be clearly labeled in `findings.md` with the tool name and timestamp.

## Implementation Inventory

### Files to Change

- `findings.md` (to be created in `plans/feature-2026-june-code-audit/`)
  1. Run `cargo clippy` and append output to `findings.md` with a header `## cargo clippy Output`
  2. Run `cargo fmt --check` and append output to `findings.md` with a header `## cargo fmt --check Output`
  3. Run `cargo check` and append output to `findings.md` with a header `## cargo check Output`
  4. Run `cargo doc --no-deps` and append output to `findings.md` with a header `## cargo doc --no-deps Output`
  5. Run `cargo audit` and append output to `findings.md` with a header `## cargo audit Output`
  6. Include a timestamp header at the top of `findings.md`

### Types, Classes, and Functions

None.

### Tests

None.

## Implementation Instructions

1. Navigate to the project root: `/home/ciasaboark/Projects/Akhsia`
2. Create a new file `findings.md` in `plans/feature-2026-june-code-audit/`
3. Add a timestamp header to `findings.md` (e.g., `# Code Audit Findings - 2026-06-29`)
4. Run each of the following commands and append their output to `findings.md`:
   - `cargo clippy` — Append with header `## cargo clippy Output`
   - `cargo fmt --check` — Append with header `## cargo fmt --check Output`
   - `cargo check` — Append with header `## cargo check Output`
   - `cargo doc --no-deps` — Append with header `## cargo doc --no-deps Output`
   - `cargo audit` — Append with header `## cargo audit Output`
5. Ensure each section is clearly separated and labeled

## Acceptance Criteria

- [x] `findings.md` exists in `plans/feature-2026-june-code-audit/`
- [x] `findings.md` contains output from all 5 tools
- [x] Each tool's output is clearly labeled with a header
- [x] A timestamp header is present at the top of `findings.md`
- [x] No errors occur during tool execution (warnings are acceptable)

## Out of Scope

- Do not fix any issues found by the tools.
- Do not modify source code files.
- Do not create or modify test files.
- Do not update documentation files.

# Verification

1. Run the following commands in the project root:
   ```
   cd /home/ciasaboark/Projects/Akhsia
   cargo clippy >> /home/ciasaboark/Projects/Akhsia/plans/feature-2026-june-code-audit/findings.md
   cargo fmt --check >> /home/ciasaboark/Projects/Akhsia/plans/feature-2026-june-code-audit/findings.md
   cargo check >> /home/ciasaboark/Projects/Akhsia/plans/feature-2026-june-code-audit/findings.md
   cargo doc --no-deps >> /home/ciasaboark/Projects/Akhsia/plans/feature-2026-june-code-audit/findings.md
   cargo audit >> /home/ciasaboark/Projects/Akhsia/plans/feature-2026-june-code-audit/findings.md
   ```
2. Verify `findings.md` exists and contains output from all 5 tools.
3. Verify each tool's output is labeled with the appropriate header.
4. Verify a timestamp header is present at the top of `findings.md`.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
