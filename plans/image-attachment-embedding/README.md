# Akhsia Image Attachment Embedding Plan

This folder contains the ticketed implementation plan for image linking,
image embedding, attachment deduplication, and attachment-aware rendering.

## Local Agent Instructions

Work exactly one ticket file at a time.

Rules:

- Work only on the ticket file with the lowest number that is still unchecked
  in the list below.
- Never work ahead.
- Never start a later ticket before the current ticket is complete.
- Always work the tickets in the specified order.
- Read the current ticket file first and make only the changes required by that
  ticket.
- Check off line items in the ticket file as you complete them.
- Make no other changes unless the ticket explicitly requires them.
- Do not modify unrelated files, format files, or clean up code outside the
  ticket scope.
- If a ticket requires tests, add or update only the tests described in that
  ticket.
- If a ticket says to stop before `cargo build` or `cargo test`, stop there and
  do not run extra verification.
- Do not add dependencies unless the ticket explicitly says they are allowed.
- The local agent must never edit `Cargo.toml` to add a new dependency on its
  own. If a ticket would need a new dependency, stop and ask for permission
  before changing the manifest.
- If the ticket or source plan reveals a missing requirement, note it in the
  final response and add it to the source plan in a later pass rather than
  guessing.
- when you finish working on a line item in a ticket, mark that line item complete
- never edit the ticket files or this readme, other than to mark line items or tickets complete.

## Completion Workflow

When a ticket is finished:

1. Check off every completed line item in the ticket file.
2. Check off the matching item in the list below.
3. Run the ticket’s required verification steps, if any.
4. Do not continue to the next ticket until the current ticket is complete.

## Active Task List

- [x] `01-attachment-schema-and-source-types.md`
- [x] `02-report-payload-attachments-and-cleanup.md`
- [x] `03-image-hash-validation-and-sanitizing-helpers.md`
- [x] `04-link-mode-and-relative-path-ui.md`
- [x] `05-embed-resize-flow-and-svg-prompt.md`
- [x] `06-renderers-and-pdf-support.md`
- [x] `07-final-validation-tests-and-docs.md`
- [x] `08-image-browse-link-or-embed-prompt.md`
- [x] `09-linked-image-rendering-and-export-paths.md`
- [x] `10-image-source-save-path-alignment.md`

## Required Order

1. `01-attachment-schema-and-source-types.md` - **COMPLETED**
2. `02-report-payload-attachments-and-cleanup.md` - **COMPLETED**
3. `03-image-hash-validation-and-sanitizing-helpers.md` - **COMPLETED**
4. `04-link-mode-and-relative-path-ui.md` - **COMPLETED**
5. `05-embed-resize-flow-and-svg-prompt.md` - **COMPLETED**
6. `06-renderers-and-pdf-support.md` - **COMPLETED**
7. `07-final-validation-tests-and-docs.md` - **COMPLETED**
8. `08-image-browse-link-or-embed-prompt.md` - **COMPLETED**
9. `09-linked-image-rendering-and-export-paths.md` - **COMPLETED**
10. `10-image-source-save-path-alignment.md` - **COMPLETED**

## Notes

- Keep the README list and the ticket checklists in sync.
- If the ticket set changes in a later pass, update this README before starting
  implementation.
- The local agent should treat the ticket files as the only implementation
  instructions unless the source plan explicitly adds more detail.
