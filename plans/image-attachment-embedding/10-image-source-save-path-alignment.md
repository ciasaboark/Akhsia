# Ticket 10: Image Source Save-Path Alignment

Expected end state: the save path, validation path, and legacy load path all use
the same source-of-truth rules. New edits are written through `ImageSourceV1`,
legacy `asset_id` values are kept only for compatibility when reading older
reports, and save-time cleanup no longer depends on the deprecated field.

Target files:

- `src/report_storage.rs`
- `src/state/report_layout_validation.rs`
- `src/state/report_layout.rs`
- `src/ui/workspace/page/editor.rs`

Checklist:

- [x] Make `ImageSourceV1` the authoritative value for all newly edited image
      frames in the editor.
- [x] Keep `asset_id` only as a compatibility field when loading older reports
      or serialized drafts.
- [x] Ensure save-time attachment cleanup retains embedded attachments based on
      `ImageSourceV1::Embedded` references, not on the deprecated `asset_id`
      field.
- [x] Ensure save-time validation checks the active source model that the
      editor now writes, rather than mixing legacy and new fields.
- [x] Preserve linked image source records during save without trying to fold
      them into the embedded attachment map.
- [x] Make sure loading an older report with only `asset_id` still opens
      successfully, but saving the report rewrites the image frame using the new
      source model.
- [x] Remove any editor/save-path assumptions that still treat `asset_id` as
      the live runtime source for new image edits.

Behavior rules:

- The deprecated field must not be the source of truth for new image edits.
- Linked images must remain linked after save.
- Embedded attachments must be kept only when a page object references them via
  `ImageSourceV1::Embedded`.
- Legacy reports may still load with `asset_id`, but the editor must migrate the
  live object state to `ImageSourceV1` before the next save.

Implementation guidance:

- Treat this ticket as the compatibility and data-model cleanup step after the
  browse and rendering tickets.
- Keep any legacy fallback paths isolated so new code paths read cleanly from
  `ImageSourceV1`.
- If a helper is needed to migrate legacy image frames on load, keep the helper
  small and local to the report-loading or editor code path.

Tests to add:

- `editor_image_frame_save_path_uses_new_source_model`
  - Create an image frame through the editor state path.
  - Assert the saved frame stores the selected `ImageSourceV1` variant and does
    not rely on `asset_id` for the live selection.
- `save_cleanup_keeps_embedded_attachment_referenced_by_source`
  - Save a report with an embedded image reference.
  - Assert the attachment survives cleanup when the source hash is still in
    use.
- `save_cleanup_preserves_linked_image_source`
  - Save a report that uses a linked image source.
  - Assert the linked source remains linked and is not converted into an
    embedded attachment.
- `legacy_asset_id_report_still_loads_and_rewrites_to_source_model_on_save`
  - Load a report that only has the deprecated `asset_id` field populated.
  - Assert it opens successfully.
  - Save it again.
  - Assert the rewritten payload uses the new source model for the image frame.

Verification:

- Do not assume this ticket is build-safe.
- If the compatibility cleanup can be finished without leaving the tree
  broken, run `cargo build` and `cargo test` at the end.
- If the ticket requires a staged migration that leaves the tree temporarily
  inconsistent, stop before verification and explain what remains to be fixed
  in the next pass.
