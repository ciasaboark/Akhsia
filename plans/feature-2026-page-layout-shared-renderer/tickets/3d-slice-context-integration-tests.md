# Ticket 014: Slice context integration tests

## Goal

Add the integration-style tests that prove overflow-aware widgets get the resolved slice context while simple widgets stay on a single slice.

## Scope

- Create `src/ui/workspace/page_layout/renderer/tests.rs`.
- Add the test module hook from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Add fixtures for:
  - a simple text-frame page
  - a query-table page with both horizontal and vertical overflow
- Exercise the render-plan helper from ticket 013 with both fixtures.
- Confirm that the simple-widget path gets a single-slice context and that the query-table path gets the correct column and row slice indexes.
- Confirm that invalid widget page indexes fail before the test helper would attempt to render anything.

## Checklist

- [ ] Create the renderer integration-test module.
- [ ] Add the module hook from `renderer/mod.rs`.
- [ ] Add fixtures for a simple widget and a query-table widget.
- [ ] Add the integration tests for simple-widget and overflow-widget slice resolution.
- [ ] Add doc comments on the test helpers where they are not obvious.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Add these tests:
  - `renderer_slice_context_integration_uses_a_single_slice_for_simple_widgets`
  - `renderer_slice_context_integration_resolves_query_table_column_and_row_slices`
  - `renderer_slice_context_integration_rejects_invalid_widget_page_indexes`
- Expected behavior:
  - a simple widget test fixture resolves to a single-slice context
  - the query-table test fixture resolves to the expected column and row slice indexes
  - invalid widget page indexes are rejected before the integration test would attempt any draw operation

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
