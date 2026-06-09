# Ticket 16: Preview Final Verification

## Goal
Remove any remaining temporary duplication, finish cleanup, and end with a clean build and test pass.

This is the final milestone verification ticket.

## Files To Change

- Modify `src/ui/workspace/page_layout/renderer/viewer.rs`
- Modify any preview helper modules created by tickets 01 through 15 if they still contain dead code or duplicate helpers

## Required Work

- Remove any dead helper copies that were only left in place while earlier tickets were being wired up.
- Remove any unused imports or unused module declarations introduced by the split.
- Confirm that the preview shell uses the new helper modules consistently.
- Confirm that the preview shell still uses placeholder page cards and does not depend on the real renderer seam yet.

## Tests To Create

Add or update a final preview-shell smoke test only if a gap still exists. If all of the helper modules already have coverage, do not duplicate tests here.

## Acceptance Criteria

- The preview canvas plan is complete.
- `cargo build` passes.
- `cargo test` passes.

## Verification

- Run `cargo build`
- Run `cargo test`

