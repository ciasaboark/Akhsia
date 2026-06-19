# Ticket: Remove the no-op report borrows in `app.rs`

Depends on: `tickets/4a-fix-mixed-connection-execution-and-opaque-error-card.md`

## Summary

`edit_report_query(...)` and `reconcile_page_sets_for_query_changes(...)` in `src/app.rs` both call `drop(report)` on a mutable reference in order to end the borrow before calling another `&mut self` method. The compiler warns that dropping a reference is a no-op, and the current code makes the borrow lifetime harder to read than it needs to be.

This ticket replaces those no-op drops with smaller scopes that end the mutable borrows naturally while keeping the existing behavior unchanged.

## Current Behavior

`src/app.rs` uses `drop(report)` in two places:

- after collecting query-edit reconciliation inputs in `edit_report_query(...)`
- after updating the saved page layout and reconciliation result in `reconcile_page_sets_for_query_changes(...)`

Those calls only drop the reference binding; they do not drop the underlying `OpenReportState`.

## Desired Behavior

After this ticket lands:

- `edit_report_query(...)` must end the mutable borrow of the loaded report by exiting a smaller scope before it calls `reconcile_page_sets_for_query_changes(...)`.
- `reconcile_page_sets_for_query_changes(...)` must end the mutable borrow of the loaded report by exiting a smaller scope before it calls `sync_shell_state()`.
- The report update, page-set reconciliation, and shell-refresh behavior must remain unchanged.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Rewrite the `edit_report_query(...)` reconciliation branch so the `loaded_reports` mutable borrow ends naturally before the reconciliation call.
  2. Rewrite `reconcile_page_sets_for_query_changes(...)` so the `loaded_reports` mutable borrow ends naturally before `self.sync_shell_state()`.
  3. Remove both `drop(report)` calls once the scopes are in place.

### Types, Classes, and Functions

#### Update

- `edit_report_query(...)` in `src/app.rs`
  - Kind: function
  - Current signature: `fn edit_report_query(&mut self, report_id: u64, draft: EditReportDraft, sender: &ComponentSender<Self>)`
  - New signature: unchanged
  - Required changes:
    1. Keep the report mutation behavior unchanged.
    2. Move the reconciliation inputs into a scope that ends the report borrow naturally before the reconciliation call.
    3. Remove the `drop(report)` call once the borrow no longer needs manual ending.

- `reconcile_page_sets_for_query_changes(...)` in `src/app.rs`
  - Kind: function
  - Current signature: `fn reconcile_page_sets_for_query_changes(&mut self, report_id: u64, old_queries: &[ReportQuery], new_queries: &[ReportQuery], diff: &ReportEditorQueryDiffV2, assets: &ReportAssetsV1, attachments: &ReportAttachmentsV1, report_file_path: Option<&Path>)`
  - New signature: unchanged
  - Required changes:
    1. Keep the page-set reconciliation and `page_layout` writeback behavior unchanged.
    2. Move the mutable report writeback into a scope that ends before `self.sync_shell_state()`.
    3. Remove the `drop(report)` call once the scope ends the borrow naturally.

### Tests

None. Existing `app::tests` already cover the save and reconciliation behavior that must remain unchanged.

## Implementation Instructions

1. In `edit_report_query(...)`, use a smaller inner scope for the mutable `loaded_reports` borrow instead of calling `drop(report)`.
2. In `reconcile_page_sets_for_query_changes(...)`, use a smaller inner scope for the mutable `loaded_reports` borrow instead of calling `drop(report)`.
3. Do not change the save flow, reconciliation data, or shell-sync behavior.
4. Keep the report page-layout writeback semantics identical.

## Acceptance Criteria

- [ ] The compiler warning about dropping a mutable reference in `app.rs` is gone.
- [ ] Query reconciliation still runs with the same data and behavior.
- [ ] Shell state still refreshes after page-set reconciliation.

## Out of Scope

- Do not change the reconciliation algorithm itself.
- Do not change the report save or edit semantics.
- Do not change the query diff payload.
- Do not change any user-visible message or dialog.

# Verification

Run these checks after implementing this ticket:

1. Run the targeted app tests:
   `cargo test app::tests -- --nocapture`
   - Expect the command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
