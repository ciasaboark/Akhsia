# Ticket: Enable Escape closing at discard-dialog call sites

Depends on: `tickets/3b-fix-discard-dialog-escape-behavior.md`

## Summary

Update every current `AkhDiscardDialog` caller to opt in to Escape closing with `with_esc_closable(true)`. The discard dialog must still default to Escape disabled, so each caller that wants Escape-to-cancel behavior must enable it explicitly.

This ticket only updates the existing discard-dialog call sites. It does not add new discard-dialog behavior.

## Current Behavior

The existing discard-dialog call sites in the app build dialogs without any explicit Escape toggle. Once the discard dialog defaults to Escape disabled, those dialogs will no longer close on Escape until their builder chains opt in.

## Desired Behavior

The following discard-dialog call sites must explicitly opt into Escape closing:

- `show_dirty_report_dialog(...)` in `src/app.rs`
- `show_dirty_reports_exit_dialog(...)` in `src/app.rs`
- `show_discard_report_changes_dialog(...)` in `src/ui/new_report_dialog.rs`
- `build_delete_confirmation_dialog(...)` in `src/ui/manage_connections.rs`
- `build_delete_prompt_confirmation_dialog(...)` in `src/ui/manage_prompts.rs`
- `build_delete_query_confirmation_dialog(...)` in `src/ui/report_editor/query_tab.rs`

Each of those dialog builders must call `.with_esc_closable(true)` so Escape continues to close the dialog and trigger the cancel path where appropriate.

## Implementation Inventory

### Files to Change

- `src/app.rs`
  1. Add `.with_esc_closable(true)` to the single-report dirty prompt builder chain.
  2. Add `.with_esc_closable(true)` to the multi-report dirty prompt builder chain.

- `src/ui/new_report_dialog.rs`
  1. Add `.with_esc_closable(true)` to the discard-changes dialog builder chain.

- `src/ui/manage_connections.rs`
  1. Add `.with_esc_closable(true)` to the delete-confirmation dialog builder chain.

- `src/ui/manage_prompts.rs`
  1. Add `.with_esc_closable(true)` to the prompt-delete dialog builder chain.

- `src/ui/report_editor/query_tab.rs`
  1. Add `.with_esc_closable(true)` to the query-delete dialog builder chain.

### Types, Classes, and Functions

#### Update

- `show_dirty_report_dialog(...)` in `src/app.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Opt into Escape closing on the discard dialog.
    2. Preserve the existing cancel/save/discard callbacks.

- `show_dirty_reports_exit_dialog(...)` in `src/app.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Opt into Escape closing on the discard dialog.
    2. Preserve the existing cancel/save/discard callbacks.

- `show_discard_report_changes_dialog(...)` in `src/ui/new_report_dialog.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Opt into Escape closing on the discard dialog.
    2. Preserve the existing cancel/discard callbacks.

- `build_delete_confirmation_dialog(...)` in `src/ui/manage_connections.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Opt into Escape closing on the discard dialog.
    2. Preserve the existing delete callback.

- `build_delete_prompt_confirmation_dialog(...)` in `src/ui/manage_prompts.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Opt into Escape closing on the discard dialog.
    2. Preserve the existing delete callback.

- `build_delete_query_confirmation_dialog(...)` in `src/ui/report_editor/query_tab.rs`
  - Kind: function
  - Current signature: unchanged
  - New signature: unchanged
  - Required changes:
    1. Opt into Escape closing on the discard dialog.
    2. Preserve the existing delete callback and SQL-specific warning text.

### Tests

None. This ticket only changes builder calls at known call sites. The Escape-close behavior itself is verified by the discard-dialog tests added in tickets `3a` and `3b`.

## Implementation Instructions

1. Update each known discard-dialog caller to chain `.with_esc_closable(true)` before the callback wiring and `show_modal(...)`.
2. Do not change any dialog text, callback behavior, or button labels.
3. Keep the opt-in Escape toggle localized to the existing discard-dialog call sites.

## Acceptance Criteria

- [x] All current discard-dialog callers explicitly opt into Escape closing.
- [x] The existing discard-dialog copy and callbacks remain unchanged.
- [x] No new dialogs are added in this ticket.

## Out of Scope

- Do not modify the discard dialog component itself.
- Do not change any error-dialog call sites.
- Do not change any button labels or warning copy.
- Do not add new discard-dialog call sites.

# Verification

Run these checks after implementing this ticket:

1. Run the focused unit tests that cover the affected call sites:
   `cargo test app::tests -- --nocapture`
   `cargo test manage_connections::tests -- --nocapture`
   `cargo test manage_prompts::tests -- --nocapture`
   `cargo test report_editor::query_tab -- --nocapture`
   `cargo test new_report_dialog::tests -- --nocapture`
   - Expect each command to exit successfully.

2. Run the project build:
   `cargo build`
   - Expect the command to exit successfully.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
