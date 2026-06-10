# Ticket 02: Persist Attachments in the Report Payload

Expected end state: the JSON report payload stores the new attachment map,
legacy reports still load, and the in-memory report model carries attachments
through save and open operations.

Target files:

- `src/report_storage.rs`
- `src/state/report_definition.rs`
- `src/state/open_report_state.rs`
- `src/state/mod.rs`

Checklist:

- [x] Add a new persisted report payload version that includes a top-level
      `attachments` property.
- [x] Update the report definition model so attachments are part of the
      in-memory report state.
- [x] Update the persisted page object payloads so image widgets serialize the
      new `ImageFrameObjectV1.source` field.
- [x] Serialize attachment data when saving a report.
- [x] Deserialize attachment data when loading a report.
- [x] Keep legacy v1-v5 reports importable by creating an empty attachment map
      during upgrade.
- [x] Update any save/open helper that currently assumes the old image-asset
      field shape.
- [x] Add unit tests that prove the new payload version round-trips and that
      legacy files still import with empty attachments.

Exact storage requirements:

- The new top-level JSON payload must keep using the existing report wrapper
  structure.
- The new field name must be `attachments`.
- The attachment map should be persisted as a hash-keyed object, not as a list
  of arbitrary records.
- The image widget payload must write `source` instead of the old asset ID
  field when saving v6 reports.
- The save path must preserve the attachment metadata added in ticket 01.
- Legacy payloads must not fail to open just because they do not have the new
  attachments field.

Implementation guidance:

- Keep the payload migration path explicit. Do not silently reinterpret the old
  image-asset field as attachments without a migration step.
- If the report definition model still has the old image-asset field shape in
  some helper code, update that helper so it uses the new attachment container
  consistently.
- Do not change editor rendering yet. This ticket is only for storage and
  model plumbing.

Tests to add or update:

- `report_v6_roundtrip_preserves_attachments_and_report_body`
  - Create a report definition with one attachment and one image reference.
  - Save it through the v6 payload path.
  - Load it back.
  - Assert the attachment map survives unchanged and the report body still
    contains the same logical report content.
  - This matters because later editor and renderer tickets depend on the saved
    attachment map being stable.
- `legacy_v5_import_starts_with_empty_attachments`
  - Load a known v5 report fixture that does not have attachments.
  - Assert the imported report has an empty attachment map instead of failing.
  - This matters because existing reports must remain openable.
- `report_save_uses_attachment_map_not_duplicate_payloads`
  - Save a report that references the same attachment from more than one place.
  - Assert the JSON payload only stores one attachment entry for that hash.
  - This matters because the hash key is the deduplication mechanism.
- `report_v6_roundtrip_preserves_image_frame_source`
  - Create a report definition with an image widget using both embedded and
    linked `ImageSourceV1` variants.
  - Save and reload the v6 payload.
  - Assert the `source` field round-trips intact and the rest of the report
    body is unchanged.
  - This matters because the new attachment model is only useful if the page
    objects themselves keep the source metadata.

Verification:

- Run `cargo build`.
- Run `cargo test`.
