# Ticket 5j: Legacy fallback test correction

## Goal

Fix the legacy fallback coverage so the test suite proves the fallback path renders unmigrated widgets instead of only proving that it returns an error.

## Scope

- Update `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`.
- Change the existing legacy fallback test coverage so it asserts the fallback path records draw operations for an unmigrated widget kind.
- Keep the registry-path test coverage intact.
- Add any test fixture needed to prove the legacy fallback path renders successfully.
- Keep the test focused on the dispatch layer and do not change the fallback implementation in this ticket.

## Checklist

- [ ] Update the legacy fallback test to expect successful rendering for supported unmigrated widgets.
- [ ] Add a fixture that proves the fallback emits draw operations.
- [ ] Preserve the registry-path coverage.
- [ ] Add doc comments on any new test helper.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/widget_dispatch.rs`
- Update these tests:
  - `widget_dispatch_uses_the_legacy_fallback_for_unregistered_widgets`
  - `widget_dispatch_returns_an_error_when_no_legacy_renderer_exists`
- Expected behavior:
  - supported unmigrated widgets render successfully through the fallback path
  - unsupported widget kinds still return an error
  - the tests no longer treat fallback success as an error case

## Verification

- `cargo test ui::workspace::page_layout::renderer::widget_dispatch -- --nocapture`

## Commit

- Commit after the ticket passes verification.
