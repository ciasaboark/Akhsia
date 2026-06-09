# 20-defaults-documentation: Document first-implementation defaults

Expected result: `cargo build` should pass after this task.

## Goal

Add a compact developer-facing defaults reference near the page layout model.

## Target Files

- `src/state/report_layout.rs`
- Or `docs/akh_format_v5.md`

## Steps

- [ ] Add documentation near the layout types or in a small linked markdown document.
- [ ] Document default paper: Letter.
- [ ] Document default orientation: Portrait.
- [ ] Document default margins: 0.25 inches.
- [ ] Document page layout version: 1.
- [ ] Document object defaults: visible true, locked false, z-index 0.
- [ ] Document table defaults: show header true, show grid lines true, column visible true, column sizing AutoFitContent.
- [ ] Document overflow defaults: text Clip, vertical CreatePages, horizontal CreatePages.
- [ ] Document page grid print order: RowMajor.
- [ ] Document repeat header defaults: false for vertical and horizontal pages.
- [ ] Document no rows behavior: ShowEmptyTable.
- [ ] Document color alpha: 255.
- [ ] Document page numbering defaults: reset at start false, starting number 1.
- [ ] Do not change runtime behavior unless adding comments reveals a tiny missing doc comment.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

