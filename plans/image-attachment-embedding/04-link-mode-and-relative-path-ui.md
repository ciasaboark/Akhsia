# Ticket 04: Link Mode and Relative Path UI

Expected end state: the image picker offers link-vs-embed selection, supports
absolute and relative paths for linked images, and records the chosen path kind
explicitly.

Target files:

- `src/ui/workspace/page/editor.rs`
- `src/image_support.rs` only if a small path helper is needed
- `src/state/report_layout.rs` only if the image source type needs a small
  compatibility helper

Checklist:

- [x] Add the link-vs-embed prompt flow to the image picker.
- [x] Add the absolute-vs-relative radio selection for linked images.
- [x] Default the link choice to absolute path.
- [x] Show the exact path that will be stored for the selected link mode.
- [x] Disable the relative-path radio when the current report has no save path
      yet, and explain why in the dialog.
- [x] Record the selected path kind in the image widget source metadata.
- [x] Show the currently selected file name in the image inspector.
- [x] Add a clear-file action for the current image widget.
- [x] Add a browse/replace action for the current image widget that preserves
       the chosen link mode.
- [x] Keep the image widget editable later regardless of how the file was
       linked.
- [x] Add unit tests for the pure path-handling helpers used by the UI.

Exact UI behavior:

- The first prompt must ask: `How do you want to reference this image?`
- The link option text must make clear that the report will remember the image
  location rather than embed the file.
- The embed option text must make clear that the report will store a copy of
  the image.
- The footer button text must be `Add Image` when Link is selected and
  `Continue` when Embed is selected.
- The linked-path label must update immediately when the user toggles between
  absolute and relative path mode.
- The selected file name label must update when the user browses a replacement
  file or clears the current file.

Path handling rules:

- Absolute path is the default.
- Relative paths are stored relative to the report file location.
- If the report has not been saved yet and there is no report file path to
  resolve against, relative linking must be disabled rather than guessed.
- The selected path string must be preserved exactly as the user chose it.

Implementation guidance:

- Keep this ticket focused on linking behavior only.
- Do not implement the image resize screen yet.
- Do not change preview rendering yet.
- If the UI needs a small helper for path display or normalization, add it in a
  way that is easy to test separately.

Tests to add:

- `image_link_mode_defaults_to_absolute_paths`
  - Build the link-mode helper state.
  - Assert the default selected mode is absolute.
  - This matters because the UI should match the agreed default behavior.
- `image_link_mode_can_generate_relative_display_path`
  - Supply a report file path and a selected source path.
  - Assert the helper shows the correct relative path representation.
  - This matters because the dialog needs to show the user what will be saved.
- `image_link_mode_preserves_selected_absolute_path`
  - Pick an absolute path and confirm the helper stores that exact path string.
  - This matters because the app must not rewrite the user’s absolute path.
- `image_inspector_shows_selected_filename_and_clear_state`
  - Build the helper state with a selected file and verify the current file
    name appears in the inspector label.
  - Clear the selection and verify the helper reports no file name and no
    attached path.
  - This matters because the user needs to know which file is currently linked
    and be able to clear it without guessing.
- `image_inspector_browse_action_preserves_current_link_mode`
  - Build helper state for absolute and relative link modes.
  - Replace the selected file and assert the helper keeps the current mode
    while updating the displayed path.
  - This matters because browsing for a replacement file must not silently
    reset link behavior.

Verification:

- Run `cargo build`.
- Run `cargo test`.
