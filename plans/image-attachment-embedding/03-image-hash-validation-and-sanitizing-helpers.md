# Ticket 03: Image Hashing, Validation, and Sanitizing Helpers

Expected end state: `src/image_support.rs` provides the reusable helpers needed
by the editor, attachment storage, preview renderer, and PDF exporter to
identify, validate, sanitize, and re-encode image files.

Target files:

- `src/image_support.rs`
- `src/state/report_layout_validation.rs` only if a small validation helper
  belongs there

Checklist:

- [x] Add a `blake3`-based helper that returns a stable source hash for raw
      image bytes.
- [x] Add a file-size cap of 100 MB for image imports.
- [x] Add helpers that validate whether a chosen file is a readable raster
      image or SVG.
- [x] Add helpers that extract pixel dimensions from image bytes without
      requiring every caller to decode the bytes again.
- [x] Add helpers that rasterize or sanitize image bytes into a canonical
      32-bit PNG byte stream for embedded raster content.
- [x] Add helpers that detect SVG files that reference external resources.
- [x] Add unit tests that prove the helpers accept supported formats and reject
      oversized or unreadable inputs.

Exact helper behavior:

- The source hash must be computed from the original file bytes, not from any
  resized or sanitized output.
- The validation helper must reject image files larger than 100 MB before any
  expensive decode or render work.
- Raster inputs must decode to RGBA through the existing `image` crate path.
- SVG inputs must decode through the existing `resvg`/`usvg` path.
- Sanitized raster output must be emitted as 32-bit PNG.
- SVG files with external references must be detected conservatively so the UI
  can ask the user whether to rasterize or keep the SVG as-is.

Implementation guidance:

- Keep the existing editor/preview decode helpers available if other modules
  already use them.
- Prefer small helper functions with direct unit tests over large all-in-one
  functions.
- Do not add new UI in this ticket. This ticket is only for reusable image
  processing helpers.

Tests to add in `src/image_support.rs`:

- `image_hash_function_is_stable_for_identical_bytes`
  - Feed the helper the same byte sequence twice.
  - Assert the hash string is identical both times.
  - This matters because embedded attachment deduplication depends on the
    hash being stable.
- `image_bytes_over_100mb_are_rejected_before_decode`
  - Feed the validation helper a synthetic input larger than 100 MB.
  - Assert the helper rejects it before attempting a decode.
  - This matters because the UI should warn or block huge images early.
- `raster_image_sanitization_returns_png_bytes_with_same_dimensions`
  - Decode a small raster fixture and sanitize it.
  - Assert the output begins with the PNG signature.
  - Assert the output dimensions match the decoded input dimensions.
  - This matters because the stored attachment bytes must become canonical PNG
    even when the original file format was different.
- `svg_external_reference_detection_returns_true_for_external_links`
  - Feed the SVG helper a fixture with external references.
  - Assert it returns `true`.
  - This matters because those SVGs need the extra rasterize/use-as-is prompt.
- `svg_without_external_reference_detection_returns_false_for_inline_only_svg`
  - Feed the SVG helper a self-contained SVG fixture.
  - Assert it returns `false`.
  - This matters because self-contained SVGs should not be forced through the
    external-reference prompt.

Verification:

- Run `cargo build`.
- Run `cargo test`.
