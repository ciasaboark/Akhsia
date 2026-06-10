# Ticket 09: Linked Image Rendering and Export Paths

Expected end state: every rendering path uses the new `ImageSourceV1` model.
Embedded images render from the attachment map, linked images render from disk
at runtime, and missing linked files fall back to a transparent canvas instead
of crashing or silently disappearing.

Target files:

- `src/ui/workspace/page/preview_renderer.rs`
- `src/export/pdf.rs`
- `src/ui/workspace/page/editor.rs` only if the editor preview path shares the
  same image rendering code
- `src/image_support.rs`

Checklist:

- [x] Replace preview rendering’s `asset_id` lookup with resolution through
      `ImageSourceV1` and the report attachment map.
- [x] Replace PDF export’s `asset_id` lookup with the same `ImageSourceV1`
      resolution logic used by preview rendering.
- [x] Make linked image rendering resolve absolute paths directly from disk.
- [x] Make linked image rendering resolve relative paths against the report
      file’s directory.
- [x] Make missing or unreadable linked image files render as transparent
      fallback content instead of panicking or aborting the render pass.
- [x] Keep embedded image rendering backed by the attachment map only.
- [x] Make the editor preview path and PDF export path use the same resolver so
      preview and exported output do not drift.

Behavior rules:

- Rendering must be driven by `ImageSourceV1`, not by the deprecated
  `asset_id` field.
- Embedded images must decode from the stored attachment bytes.
- Linked images must be read from disk at render time.
- If a linked file is missing, unreadable, or not decodable, rendering must
  skip that image gracefully and keep the rest of the report visible.
- The same image bytes must be interpreted the same way in preview and PDF
  output.

Implementation guidance:

- Prefer one shared helper in `src/image_support.rs` that returns renderable
  decoded image data for both embedded and linked sources.
- Pass the report path or base path into the renderer so relative linked paths
  can be resolved deterministically.
- Keep the existing fallback canvas behavior for missing images consistent
  across the editor preview and PDF exporter.
- Do not change the browse flow in this ticket; that is covered by ticket 08.

Tests to add:

- `preview_renderer_renders_embedded_image_from_attachment_hash`
  - Create a report with one embedded attachment and one image widget pointing
    at that attachment hash.
  - Assert the preview path decodes and paints the image from the attachment
    map.
- `preview_renderer_renders_linked_image_when_file_exists`
  - Point an image widget at a real linked image file.
  - Assert preview rendering resolves and paints that file.
- `preview_renderer_uses_transparent_canvas_when_link_target_is_missing`
  - Point an image widget at a missing linked file.
  - Assert the renderer returns the transparent fallback path and does not
    panic.
- `pdf_export_renders_embedded_image_from_attachment_hash`
  - Export a report with an embedded image attachment.
  - Assert the PDF path resolves the attachment bytes and includes image output.
- `pdf_export_renders_linked_image_when_file_exists`
  - Export a report with a linked image file that exists.
  - Assert the exporter resolves and uses that file.

Verification:

- Do not assume this ticket is build-safe.
- If the ticket can be completed without leaving the tree broken, run `cargo
  build` and `cargo test` at the end.
- If the renderer and exporter need to be partially updated first, stop before
  verification and report that the follow-up ticket is required to restore the
  full build.
