# Ticket 07: Cleanup, Reference Validation, and Final Tests

Expected end state: unused attachments are removed before save, missing
attachment references are rejected by validation, and the new image-attachment
flow has the final regression tests needed to keep the implementation stable.

Target files:

- `src/report_storage.rs`
- `src/state/report_layout_validation.rs`
- `src/state/report_layout.rs` only if a small reference helper is needed
- `docs/report-file-format.md` only if the attachment schema needs to be
  documented for the JSON payload

Checklist:

- [x] Remove embedded attachments from the report before save when no image
      widget references them anymore.
- [x] Validate that every embedded image reference points to an existing
      attachment in the report attachment map.
- [x] Validate that attachment metadata is consistent for image attachments.
- [x] Add the final deduplication regression test showing that multiple image
      widgets can safely share one embedded attachment.
- [x] Add any small documentation update needed to describe the new top-level
      attachments property.
- [x] Add the final tests that prove the cleanup rules work before the plan is
      considered complete.

Cleanup rules:

- If at least one image widget references an embedded attachment hash, keep
  that attachment.
- If no widgets reference the hash, delete the attachment before save.
- Do not remove linked image paths during cleanup; they are not embedded
  attachments.
- Validation must reject a report if an image widget references an embedded
  attachment hash that does not exist in the attachment map.

Implementation guidance:

- This ticket is the final policy gate for the attachment system.
- Use the reference helper from earlier tickets instead of re-scanning every
  object in multiple places.
- Keep the validation errors explicit and user-readable so missing references
  are easy to diagnose.

Tests to add:

- `report_save_removes_unreferenced_attachments`
  - Save a report with an embedded attachment that is no longer referenced by
    any widget.
  - Assert the saved payload does not include that attachment.
  - This matters because the report file should not carry dead data.
- `report_layout_validation_rejects_missing_embedded_attachment`
  - Create an image widget that references a hash not present in the
    attachment map.
  - Assert validation returns an error.
  - This matters because broken attachment references should be caught before
    the report is used.
- `report_layout_validation_accepts_referenced_attachment`
  - Create an image widget that references an existing attachment hash.
  - Assert validation passes.
  - This matters because valid reports must not be rejected.
- `multiple_widgets_can_share_one_embedded_attachment_without_duplicates`
  - Create two image widgets that point to the same embedded hash.
  - Save the report.
  - Assert the attachment map contains only one copy of the data.
  - This matters because the hash is supposed to deduplicate shared files.

Verification:

- Run `cargo build`.
- Run `cargo test`.
