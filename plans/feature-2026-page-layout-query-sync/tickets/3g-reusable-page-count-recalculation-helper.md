# Reusable page count recalculation helper

## Security finding

None. This is a correctness and maintainability follow-up for the page-layout browser.

## Impact

The page-layout preview caches `PageSetSummary.page_count` when a page set is first synthesized, but page-set edits can change the rendered pagination later. Recomputing the count through a shared helper keeps preview navigation, "more pages" handling, and future page-count refresh hooks aligned with the current page-set contents.

## Required changes

- [ ] Add a reusable helper in `src/ui/workspace/page_layout/common/layout_adapter.rs` that computes the rendered page count for one page set from the current layout inputs.
- [ ] Add a small wrapper that updates `PageSetSummary.page_count` in place after an edit changes the page-set contents.
- [ ] Call the shared helper from the page-set browser edit callback and the page-set object update callback so edits refresh the cached count immediately.
- [ ] Add a regression test that mutates a page set in a way that changes pagination and confirms the cached page count updates.

## Files likely involved

- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/ui/workspace/page_layout/editor/page_sets/browser.rs`
- `src/ui/workspace/page_layout/editor/page_sets/page_set_editor.rs`
- `src/ui/workspace/page_layout/renderer/viewer_navigation.rs`
- `src/ui/workspace/page_layout/common/layout_adapter.rs` tests

## Verification

- [ ] Run `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`
- [ ] Run `cargo test ui::workspace::page_layout::editor::page_sets -- --nocapture`
- [ ] Run `cargo test ui::workspace::page_layout::renderer::viewer_navigation -- --nocapture`

## Review notes

This ticket is the reusable version of the page-count refresh behavior already described in milestone 3. The helper needs to be callable both during initial synthesis and after later edits, otherwise the preview browser can keep using stale counts.
