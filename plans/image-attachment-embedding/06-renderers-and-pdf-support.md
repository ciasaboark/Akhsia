# Ticket 06: Preview and PDF Rendering for Image Sources

Expected end state: the editor preview and the PDF exporter can render both
embedded attachments and linked image paths through the new image-source model.

Target files:

- `src/ui/workspace/page/preview_renderer.rs`
- `src/export/pdf.rs`
- `src/image_support.rs` only if a shared render helper is needed
- `src/ui/workspace/page/editor.rs` only if a tiny editor-preview bridge helper
  is needed

Checklist:

- [x] Make preview rendering resolve embedded images from the attachment map by
      hash.
- [x] Make preview rendering resolve linked images from disk using the stored
      absolute or relative path.
- [x] Make preview rendering fall back to a transparent canvas for missing or
      unreadable linked files.
- [x] Make PDF export follow the same image-source rules as preview rendering.
- [x] Keep the image decode path shared so preview and export do not drift.
- [x] Add tests that prove embedded and linked images render through the new
      source model.

Rendering rules:

- Embedded images must render from the in-memory attachment map only.
- Linked images must be resolved from disk at render time.
- Missing linked files must not panic or abort rendering.
- The same decode logic should be reused for preview and PDF output so both
  paths treat the image bytes the same way.

Implementation guidance:

- Prefer one shared helper for resolving an `ImageSourceV1` into renderable
  bytes rather than duplicating the lookup logic in preview and PDF code.
- Keep the fallback transparent canvas behavior consistent between preview and
  PDF.
- Do not change the editor dialog flow in this ticket.

Tests to add:

- `preview_renderer_renders_embedded_image_from_attachment_hash`
  - Build a report with one embedded image attachment and one image widget that
    references it by hash.
  - Assert the preview renderer decodes and paints that attachment.
  - This matters because embedded images must appear in the editor preview.
- `preview_renderer_renders_linked_image_when_file_exists`
  - Point an image widget at a linked file path that exists.
  - Assert preview rendering resolves and paints the linked file.
  - This matters because linked images still need to display when available.
- `preview_renderer_uses_transparent_canvas_when_link_target_is_missing`
  - Point an image widget at a missing linked file.
  - Assert rendering returns a transparent fallback instead of a crash.
  - This matters because reports should remain open even when a linked asset is
    missing.
- `pdf_export_renders_embedded_image_from_attachment_hash`
  - Export a report with an embedded image attachment.
  - Assert the PDF export path looks up the embedded bytes and emits image
    output.
  - This matters because the file export must match the on-screen rendering.
- `pdf_export_renders_linked_image_when_file_exists`
  - Export a report with a linked image path that exists.
  - Assert the exporter resolves and uses that file.
  - This matters because linked images must still print when the source file is
    present.

Verification:

- Run `cargo build`.
- Run `cargo test`.
