# Remove unused page setup label helper

## Security finding

None. This is a cleanup ticket for stale page-layout code.

## Impact

`page_setup_label()` was introduced as a compact page-setup summary formatter, but the current browser and details UI no longer call it. Leaving dead helper code in place increases maintenance burden and makes it harder to tell which label logic is still part of the active UI contract.

## Required changes

- [x] Remove `page_setup_label()` from `src/ui/workspace/page_layout/common/layout_adapter.rs`.
- [x] Remove the unused import of `page_setup_label` from `src/ui/workspace/page_layout/editor/page_sets/details.rs`.
- [ ] Run the page-layout editor and renderer test suites to confirm the cleanup does not affect active label paths.

## Files likely involved

- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/ui/workspace/page_layout/editor/page_sets/details.rs`

## Verification

- [x] Run `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`
- [x] Run `cargo test ui::workspace::page_layout::editor::page_sets::details -- --nocapture`
- [x] Confirm the page-set browser and details panel still render the expected paper-size and orientation text through the active UI paths

## Review notes

The helper appears to have been introduced during the `page_layout` module refactor and is no longer referenced after later UI updates. This ticket removes the dead code instead of preserving an unused formatter.
