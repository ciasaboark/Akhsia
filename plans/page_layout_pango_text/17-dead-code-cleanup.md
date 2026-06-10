# 17 - Dead Code Cleanup

## Goal
Remove helper code that became unnecessary after the Pango text-layout refactor, including duplicate Cairo-style text helpers that are no longer part of the active drawing path.

## Files to Modify

- Update `src/ui/workspace/page_layout/editor/canvas.rs`
- Update `src/ui/workspace/page_layout/renderer/preview.rs`
- Update `src/ui/workspace/page_layout/common/text_layout.rs` if any shared helper signatures need to shrink as part of the cleanup

## Implementation

Clean up the refactor leftovers:

- remove unused Cairo text-style helpers that are no longer called
- remove duplicate alignment or placement helpers if the shared Pango helper layer now provides the same behavior
- remove any dead Cairo text measurement helpers that survived the refactor
- keep the shared helper layer as the single source of truth for text measurement and alignment math

Do not change behavior in this ticket. It should only delete code that is proven unused after the earlier fixes land.

## Tests to Add

No new tests are required for this cleanup ticket if the removed code is already covered by the earlier focused tests.

## Verification

Run:

- `cargo test ui::workspace::page_layout::common::text_layout -- --nocapture`
- `cargo test ui::workspace::page_layout::editor::canvas -- --nocapture`
- `cargo test ui::workspace::page_layout::editor::widgets::query_table -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::preview -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::pdf -- --nocapture`
- `cargo build`
- `cargo test`

Status:

- The focused commands passed.
- `cargo build` passed.
- `cargo test` failed in `ui::workspace::page_layout::editor::tests::grid_snap_uses_metric_and_us_page_increments`, which is outside this cleanup ticket's dead-code scope.

## Completion Criteria

- The unused helper code is removed.
- The shared Pango helper layer remains the only active measurement and alignment implementation.
- The cleanup passes the existing verification commands.
