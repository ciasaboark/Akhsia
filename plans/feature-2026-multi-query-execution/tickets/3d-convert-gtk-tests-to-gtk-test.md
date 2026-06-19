# Ticket: Convert GTK tests to `#[gtk::test]`

Depends on: `tickets/3c-wire-batch-card-into-overlay.md`

## Summary

The workspace batch-card UI and renderer parity tests currently initialize GTK manually with module-local `OnceLock` helpers or direct `gtk::init()` calls. That setup is not safe for the full test binary because GTK is process-global and thread-affine.

Convert the two GTK-using tests to `#[gtk::test]` so the GTK runtime is initialized by the test harness instead of by ad hoc per-module helper code. This ticket is only about the test harness change. It must not change runtime product behavior.

## Current Behavior

Two tests in the workspace codebase initialize GTK manually:

1. `src/ui/workspace/query_execution_card.rs`
   - `build_query_execution_card_renders_the_title_and_connection_rows`
   - uses a local `ensure_gtk_initialized()` helper backed by `OnceLock`

2. `src/ui/workspace/page_layout/renderer/tests.rs`
   - `parity_tests_render_shared_results_through_preview_and_pdf_adapters`
   - calls `gtk::init()` directly in the test body

Because GTK initialization is process-global, the current setup can collide when the full `ui::workspace` test suite runs. The collision shows up as a GTK thread-affinity panic or a later shutdown crash.

## Desired Behavior

After this ticket:

1. Both tests must be annotated with `#[gtk::test]`.
2. Neither test may call `gtk::init()` directly.
3. `src/ui/workspace/query_execution_card.rs` must no longer contain the `ensure_gtk_initialized()` helper or its `OnceLock` import.
4. The tests must still build and assert the same widget behavior they assert today.
5. The full `ui::workspace` test suite must run without the GTK double-init crash.

## Implementation Inventory

### Files to Change

- `src/ui/workspace/query_execution_card.rs`
  1. Remove the `OnceLock`-based `ensure_gtk_initialized()` helper.
  2. Change `build_query_execution_card_renders_the_title_and_connection_rows` to use `#[gtk::test]` instead of calling the helper.
  3. Keep the existing widget assertions unchanged.

- `src/ui/workspace/page_layout/renderer/tests.rs`
  1. Change `parity_tests_render_shared_results_through_preview_and_pdf_adapters` to use `#[gtk::test]`.
  2. Remove the direct `gtk::init()` call from that test.
  3. Keep the PDF and preview assertions unchanged.

- `plans/feature-2026-multi-query-execution/README.md`
  1. Add this ticket to milestone 3 in implementation order.
  2. Check off this ticket only after the test suite passes.
  3. Leave the remaining milestone order unchanged.

### Types, Classes, and Functions

#### Update

- `build_query_execution_card_renders_the_title_and_connection_rows` in `src/ui/workspace/query_execution_card.rs`
  - Kind: test function
  - Current signature: `fn build_query_execution_card_renders_the_title_and_connection_rows()`
  - New signature: `fn build_query_execution_card_renders_the_title_and_connection_rows()`
  - Required changes:
    1. Add `#[gtk::test]` above the test function.
    2. Remove the `ensure_gtk_initialized()` call from the body.
    3. Preserve all current widget assertions and fixture data.
  - Behavior to preserve:
    - The test must still verify the title, status text, connection labels, truncation helper output, and status icons.

- `parity_tests_render_shared_results_through_preview_and_pdf_adapters` in `src/ui/workspace/page_layout/renderer/tests.rs`
  - Kind: test function
  - Current signature: `fn parity_tests_render_shared_results_through_preview_and_pdf_adapters()`
  - New signature: `fn parity_tests_render_shared_results_through_preview_and_pdf_adapters()`
  - Required changes:
    1. Add `#[gtk::test]` above the test function.
    2. Remove the inline `gtk::init()` call.
    3. Preserve the shared result fixture and the PDF/preview rendering assertions.
  - Behavior to preserve:
    - The test must still verify that the shared result renders successfully through both preview and PDF adapters.

- `ensure_gtk_initialized` in `src/ui/workspace/query_execution_card.rs`
  - Kind: private helper function
  - Remove because GTK initialization should be handled by `#[gtk::test]`.
  - Also remove the `OnceLock` import used only by this helper.

#### Remove

- `ensure_gtk_initialized` from `src/ui/workspace/query_execution_card.rs`
  - Kind: private helper function
  - Remove because `#[gtk::test]` should own GTK setup for the test.
  - Also remove these imports/usages:
    - `std::sync::OnceLock`
    - the call site inside `build_query_execution_card_renders_the_title_and_connection_rows`
  - Behavior that replaces it:
    - GTK initialization is performed by the test harness before the test body runs.

### Tests

#### Update

- Test file: `src/ui/workspace/query_execution_card.rs`
  - Existing test name: `build_query_execution_card_renders_the_title_and_connection_rows`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Convert the test to `#[gtk::test]`.
    2. Remove the manual GTK initialization helper call.
    3. Leave the widget-tree assertions unchanged.
  - Expect:
    - The test still passes on its own.
    - The test no longer causes GTK initialization collisions when the full workspace suite runs.
  - Existing behavior to preserve:
    - The card shell still renders the same labels and status icons as before.

- Test file: `src/ui/workspace/page_layout/renderer/tests.rs`
  - Existing test name: `parity_tests_render_shared_results_through_preview_and_pdf_adapters`
  - New test name: unchanged
  - Test type: unit
  - Required changes:
    1. Convert the test to `#[gtk::test]`.
    2. Remove the direct `gtk::init()` call.
    3. Leave the preview and PDF assertions unchanged.
  - Expect:
    - The test still passes on its own.
    - The test no longer conflicts with other GTK-using tests in the same binary.
  - Existing behavior to preserve:
    - The test still verifies the shared result fixture against both rendering adapters.

## Implementation Instructions

1. In `src/ui/workspace/query_execution_card.rs`, replace the manual GTK initialization helper with `#[gtk::test]` on `build_query_execution_card_renders_the_title_and_connection_rows`.
2. Delete the `ensure_gtk_initialized()` helper and its `OnceLock` import.
3. In `src/ui/workspace/page_layout/renderer/tests.rs`, replace the manual `gtk::init()` call with `#[gtk::test]` on `parity_tests_render_shared_results_through_preview_and_pdf_adapters`.
4. Keep the body of each test otherwise unchanged so the assertions continue to cover the same widget behavior.
5. Update `plans/feature-2026-multi-query-execution/README.md` to add this ticket to milestone 3 after `3c-wire-batch-card-into-overlay.md`.
6. Run the verification steps below.

## Acceptance Criteria

- [x] The query execution card test uses `#[gtk::test]` and no longer calls a manual GTK initializer.
- [x] The renderer parity test uses `#[gtk::test]` and no longer calls `gtk::init()` directly.
- [x] The full `ui::workspace` test suite runs without the GTK double-initialization failure.
- [x] The plan README lists this ticket in milestone 3 in the correct order.

## Out of Scope

- Do not change batch-card rendering behavior.
- Do not change the shared result preview or PDF rendering logic.
- Do not add new GTK tests beyond the two explicitly named here.
- Do not change the application runtime or GTK initialization outside these two test functions.

# Verification

Run these checks after implementing this ticket:

1. Run the two targeted GTK tests individually:
   `cargo test ui::workspace::query_execution_card::tests::build_query_execution_card_renders_the_title_and_connection_rows -- --nocapture --test-threads=1`
   `cargo test ui::workspace::page_layout::renderer::tests::parity_tests_render_shared_results_through_preview_and_pdf_adapters -- --nocapture --test-threads=1`
   - Expect both commands to exit successfully.

2. Run the full workspace suite:
   `cargo test ui::workspace:: -- --nocapture --test-threads=1`
   - Expect the command to exit successfully without the GTK `Attempted to initialize GTK from two different threads` failure.

If any verification step fails, only fix failures using changes explicitly allowed by this ticket. If the fix appears to require changing files, behavior, tests, or configuration outside this ticket, stop and notify the user instead of expanding the scope.
