# Ticket 01: Attachment Schema and Image Source Types

Expected end state: the new attachment and image-source data types exist,
serialize cleanly, and can round-trip through JSON without losing metadata.
This ticket should stay small and focused on type definitions only.

Target files:

- `src/state/report_layout.rs`
- `src/state/mod.rs`

Checklist:

- [x] Add a report-level attachment container type named
      `ReportAttachmentsV1`.
- [x] Add a single attachment record type named `ReportAttachmentV1`.
- [x] Add a broad attachment-kind enum named `ReportAttachmentKindV1`.
- [x] Add an image-link-path enum named `ImageLinkPathKindV1`.
- [x] Add an image-source enum named `ImageSourceV1`.
- [x] Add `width` and `height` metadata fields to the attachment record so
      image attachments do not need to be decoded just to read their pixel
      dimensions.
- [x] Update `ImageFrameObjectV1` so it stores `ImageSourceV1` instead of the
      old single asset ID field.
- [x] Keep the new types independent from the existing rendering logic in this
      ticket.
- [x] Re-export the new types from `src/state/mod.rs`.
- [x] Add unit tests that prove the new types serialize and deserialize with
      their metadata intact.

Exact type requirements:

- `ReportAttachmentsV1` must contain a `HashMap<String, ReportAttachmentV1>`
  named `attachments`.
- `ReportAttachmentV1` must include:
  - `source_hash: String`
  - `kind: ReportAttachmentKindV1`
  - `mime_type: String`
  - `width: Option<u32>`
  - `height: Option<u32>`
  - `data_base64: String`
  - `original_filename: Option<String>`
- `ReportAttachmentKindV1` must include at least `Image` and `Font`.
  - The goal is to make future attachment categories possible without another
    schema rewrite.
- `ImageLinkPathKindV1` must include:
  - `Absolute`
  - `Relative`
- `ImageSourceV1` must include:
  - `Embedded { attachment_hash: String }`
  - `Linked { path: String, path_kind: ImageLinkPathKindV1 }`

`ImageFrameObjectV1` must include:

- `source: ImageSourceV1`
- the existing `background_color`, `opacity_percent`, and `fit_mode` fields
  must remain unchanged

Implementation guidance:

- Use comments on every new public or crate-visible type and function.
- Keep the attachment key as the hash string itself. Do not invent a separate
  numeric attachment ID.
- Do not change the existing image rendering paths in this ticket.
- Do not remove the existing image-asset model yet if other code still depends
  on it. This ticket is only about introducing the new schema types cleanly.

Tests to add in `src/state/report_layout.rs`:

- `report_attachment_schema_roundtrips_with_metadata`
  - Build a `ReportAttachmentsV1` with one image attachment that has a hash,
    MIME type, width, height, and filename.
  - Serialize it to JSON and deserialize it back.
  - Assert that the hash key, MIME type, width, height, and filename all
    survive the round trip.
  - This matters because later tickets will rely on this metadata being
    available without decoding the file bytes.
- `image_source_serializes_linked_and_embedded_variants`
  - Serialize both `ImageSourceV1::Embedded` and `ImageSourceV1::Linked`.
  - Assert the variant tags and fields are preserved in the JSON output.
  - This matters because the editor will use these exact variants to decide
    whether an image is stored in the report or resolved from disk.
- `image_frame_serializes_source_variants`
  - Build an `ImageFrameObjectV1` with embedded and linked source variants.
  - Serialize and deserialize the frame.
  - Assert the `source` field round-trips with the correct variant and that the
    existing frame styling fields are unchanged.
  - This matters because later tickets need the widget payload itself to carry
    the new source metadata, not just the attachment records.
- `report_attachments_lookup_uses_hash_key`
  - Insert one attachment under a known hash.
  - Assert lookup by that hash returns the same attachment.
  - Assert lookup by a missing hash returns nothing.
  - This matters because deduplication and cleanup both depend on the hash
    being the canonical map key.

Verification:

- Run `cargo build`.
- Run `cargo test`.
