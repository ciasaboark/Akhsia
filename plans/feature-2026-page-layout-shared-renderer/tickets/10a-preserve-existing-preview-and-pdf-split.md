# Ticket 031: Preserve existing preview and PDF split

## Goal

Keep the existing preview and PDF widget paths intact for widgets that have not yet been migrated while the shared renderer contract is being introduced and verified.

## Scope

- Update `src/ui/workspace/page_layout/renderer/preview.rs` and `src/ui/workspace/page_layout/renderer/pdf.rs` only as needed to preserve the current legacy paths while the shared seam lands.
- Keep the old preview widget drawing path available only for widgets that are not yet migrated.
- Keep the old PDF widget drawing path available only for widgets that are not yet migrated.
- Add explicit fallback wiring so the plan does not silently break existing output or hide failures in widgets that are already migrated.
- Avoid deleting or rewriting the old paths until the corresponding widget groups have been verified on the shared path.

## Checklist

- [x] Keep the legacy preview and PDF code paths available.
- [x] Add explicit fallback wiring where needed.
- [x] Preserve current behavior for widgets not yet migrated.
- [x] Add doc comments on any new fallback helpers.
- [x] Add unit tests covering the fallback behavior.
- [x] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/preview.rs`
- File: `src/ui/workspace/page_layout/renderer/pdf.rs`
- Add these tests:
  - `preview_legacy_fallback_keeps_existing_widget_paths_available`
  - `pdf_legacy_fallback_keeps_existing_widget_paths_available`
  - `legacy_preview_and_pdf_paths_remain_usable_for_unmigrated_widgets`
- Expected behavior:
  - widgets that have not been migrated can still render through the existing path
  - widgets that have already migrated do not fall back to the legacy path
  - the fallback behavior is explicit and does not silently alter output
  - the shared seam does not require a full widget rewrite before it can coexist with the old path

## Verification

- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::pdf -- --nocapture`

## Commit

- Commit after the ticket passes verification.
