# Ticket 05: Embed Resize Flow and SVG Rasterize Prompt

Expected end state: embedding an image opens the resize workflow in the same
window, standard sizes and custom sizes behave as specified, and SVG files that
reference external resources get the extra rasterize/use-as-is prompt.

Target files:

- `src/ui/workspace/page/editor.rs`
- `src/image_support.rs`
- `src/state/report_layout.rs` only if a small image-size enum or helper is
  needed

Checklist:

- [x] Add the embed-vs-continue path after the image is validated and accepted.
- [x] Add the SVG `Rasterize Image` / `Use as-is` prompt when the SVG contains
      external references.
- [x] Reuse the same window for the embed sizing workflow.
- [x] Add the left-side image preview pane with bottom overlay metadata.
- [x] Add the standard size dropdown values:
      `Use original size`, `Small`, `Medium`, `Large`, `X-Large`, `Custom`.
- [x] Omit any standard sizes that would be larger than the original image.
- [x] Enable the width and height inputs only when `Custom` is selected.
- [x] Add the aspect-ratio lock/unlock toggle between the width and height
      inputs.
- [x] Preserve the lock state when the user returns to `Custom`.
- [x] Default small/medium/large/x-large selection according to the 10 MB rule.
- [x] Add tests that verify the sizing rules and the SVG prompt behavior.

Sizing rules:

- `Small` is approximately one eighth of a letter page width.
- `Medium` is approximately one quarter of a letter page width.
- `Large` is approximately one half of a letter page width.
- `X-Large` is the full letter page width.
- All standard sizes must preserve aspect ratio.
- Any size that exceeds the original pixel dimensions must be omitted.
- `Use original size` and standard sizes keep the width/height inputs disabled.
- `Custom` enables width/height input and enables the lock toggle.
- Width and height may never exceed the original dimensions.

Default choice rules:

- If the image is under 10 MB, default to `Use original size`.
- If the image is 10 MB or larger, default to the largest available standard
  size in descending order:
  - `X-Large`
  - `Large`
  - `Medium`
  - `Small`
  - `Use original size`
- If no standard sizes are available, fall back to `Use original size`.

Preview/overlay rules:

- The preview pane must scale the image to fit the available left side while
  preserving aspect ratio.
- The size-information overlay must sit on the bottom of the preview pane.
- The overlay must be semi-transparent and should show file size and pixel
  dimensions.
- The preview should update if the window is resized so the user can see the
  image at the new available size.

Implementation guidance:

- Use the helper functions from ticket 03 for decode, dimensions, and SVG
  external-reference detection.
- Do not wire preview rendering in this ticket; this is only the embedding
  workflow UI and size selection.
- Keep the window behavior deterministic so the local agent does not invent
  new states or random defaults.

Tests to add:

- `image_resize_defaults_to_use_original_for_small_files`
  - Simulate a file smaller than 10 MB.
  - Assert the default selected option is `Use original size`.
  - This matters because small files should not force resizing.
- `image_resize_defaults_to_largest_available_standard_size_for_large_files`
  - Simulate a file at or above 10 MB and present standard sizes that fit the
    original dimensions.
  - Assert the default selection chooses the largest available preset.
  - This matters because large images should be guided toward a sensible
    starting size.
- `image_resize_dropdown_omits_sizes_larger_than_original`
  - Use a small original image and confirm larger presets are not offered.
  - This matters because the dialog must not let the user pick invalid preset
    sizes.
- `image_custom_size_fields_lock_aspect_ratio_by_default`
  - Switch to `Custom`.
  - Assert the lock starts enabled and the width/height fields are enabled.
  - This matters because the UI should start in the safest state.
- `image_svg_external_refs_show_rasterize_or_use_as_is_prompt`
  - Feed the dialog an SVG with external references.
  - Assert the extra rasterize/use-as-is prompt is shown.
  - This matters because those SVGs need a safety decision before embed.
- `image_svg_use_as_is_skips_resize_panel`
  - Choose `Use as-is` for a safe SVG.
  - Assert the flow does not force the resize panel.
  - This matters because the user should not be blocked from embedding a
    self-contained SVG.

Verification:

- Run `cargo build`.
- Run `cargo test`.
