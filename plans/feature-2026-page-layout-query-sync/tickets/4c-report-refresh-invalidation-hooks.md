# Ticket 014: Report refresh invalidation hooks

## Goal

Trigger thumbnail and page-count refresh work when query-result updates affect pagination, not just when the report editor apply delta arrives.

## Scope

- Add runtime hooks for query-result updates that can affect page counts or visible thumbnails.
- Reuse the same invalidation path as the apply-delta flow where possible.
- Keep the logic on the renderer/runtime side and avoid editor UI changes.
- Make sure the page-preview refresh path sees changes from rerun results as well as structural query changes.

## Types and helpers

- Add `ReportRefreshInvalidationV1` with at least:
  - `report_id: u64`
  - `changed_query_names: Vec<String>` or query UUIDs once milestone 2 is active
  - `reason: PageSetRefreshReasonV1`
- Add `fn install_report_refresh_invalidation_hooks(on_invalidate: Rc<dyn Fn(ReportRefreshInvalidationV1)>)` in `src/ui/workspace/page_layout/mod.rs` or a nearby runtime module.
- Make the hook accept a closure that receives the invalidation payload and can forward it to the page-set/browser refresh path.
- Reuse the same invalidation input type from ticket 3b so query-result updates and apply-delta changes take the same code path.
- Keep the runtime hook narrow: it should only report that an invalidation occurred, not decide which widgets to rerender itself.

## Files likely involved

- `src/ui/workspace/page_layout/mod.rs`
- `src/ui/workspace/page_layout/common/layout_adapter.rs`
- `src/ui/workspace/page_layout/common/runtime.rs`
- `src/ui/workspace/page_layout/renderer/viewer.rs`

## Checklist

- [ ] Add the runtime invalidation hook(s).
- [ ] Reuse the existing page-count/thumbnail refresh path.
- [ ] Add doc comments on the new hooks.
- [ ] Commit the changes after verification.

## Tests

- Add tests that verify query-result updates trigger the refresh path when they affect pagination.
- Add tests that verify unchanged inputs do not retrigger work.
- Include at least one case where the query result changes but the page count does not, so the invalidation path stays conservative.

## Verification

- `cargo test ui::workspace::page_layout::common::layout_adapter -- --nocapture`
- `cargo test ui::workspace::page_layout::renderer::viewer -- --nocapture`

## Commit

- Commit after the ticket passes verification.
