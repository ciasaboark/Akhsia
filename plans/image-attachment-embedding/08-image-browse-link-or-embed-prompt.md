# Ticket 08: Image Browse Link-or-Embed Prompt

Expected end state: when a user clicks `Browse` on an image widget, the editor
opens the normal OS file selector first. After the user picks a file, the editor
hashes the file and checks whether that content is already present as an
embedded attachment. If the hash already exists, the editor reuses the existing
embedded image immediately and does not ask the user about resizing or
embedding again. If the hash is new, the editor then asks whether the image
should be linked or embedded. Linked images must preserve the selected
absolute/relative path mode when the user later picks a new file for the same
frame.

Target files:

- `src/ui/workspace/page/editor.rs`
- `src/image_support.rs` only if a small shared helper is needed for path-mode
  selection or display text
- `src/state/report_layout.rs` only if a tiny editor-facing helper is needed
  for source inspection

Checklist:

- [x] Keep the existing OS file selector as the first step of the browse flow.
- [x] After the user picks a file, hash the file contents and check whether the
      report already has an embedded attachment with that hash.
- [x] If the hash already exists in the attachment map, reuse that embedded
      image immediately and skip the link/embed dialog and any resize prompt.
- [x] If the hash is new, show a modal choice dialog that asks whether the
      selected image should be `Link`ed, `Embed`ded, or `Cancel`led.
- [x] If the user chooses `Link`, ask whether the stored path should be
      absolute or relative to the current report file path.
- [x] If the report file path is unavailable, allow only the absolute linked
      path flow and make that restriction explicit in the dialog.
- [x] If the user chooses `Embed`, read the file bytes only after the mode is
      confirmed, then continue using the embedded-attachment path.
- [x] When the selected file is new but the image frame already has a linked
      source, preserve the current source mode unless the user explicitly
      switches modes in the prompt after the file is chosen.
- [x] Update the inspector label so linked images display the selected path in
      the chosen mode and embedded images display the existing attachment/file
      label behavior.
- [x] Update the image-frame mutation path so the editor writes the correct
      `ImageSourceV1` variant for the selected mode instead of only updating the
      legacy `asset_id` field.

Behavior rules:

- The file picker alone must never decide whether the image is linked or
  embedded.
- The file picker must still be the first UI shown when the user chooses
  `Browse`.
- Hash lookup must happen before any embed or link prompt so already-known
  embedded images can be reused without asking the user to reconfigure them.
- The code must not read image bytes until the user has chosen `Embed`.
- Linked images must record the chosen path mode at selection time so the user
  can later replace the file without losing the original link style.
- The browse flow must be cancel-safe: canceling the link/embed prompt must
  leave the image frame unchanged.

Implementation guidance:

- Prefer a small helper that turns the current image frame state into the
  correct prompt default, so the browse logic does not need to duplicate mode
  inference.
- Keep the prompt logic in the editor layer; do not move the actual image
  loading rules into unrelated modules for this ticket.
- If the editor needs a temporary helper for prompt response handling, keep it
  local to `src/ui/workspace/page/editor.rs`.

Tests to add:

- `image_frame_source_mode_is_preserved_when_replacing_existing_image`
  - Start with an image frame that is already linked or embedded.
  - Simulate the browse flow choosing the same mode again.
  - Assert the resulting frame keeps the original mode instead of resetting to
    the other variant.
- `browse_flow_does_not_read_file_bytes_before_mode_is_selected`
  - Extract the file-selection path into a helper if needed.
  - Assert the helper does not touch the file contents until after the link or
    embed choice is made.
  - This matters because the prompt must happen before any irreversible image
    work starts.

Verification:

- Do not assume this ticket is build-safe.
- If the ticket can be completed without leaving the tree broken, run `cargo
  build` and `cargo test` at the end.
- If the ticket needs a temporary partial refactor, stop before verification
  and report that the build is intentionally left for the next ticket.
