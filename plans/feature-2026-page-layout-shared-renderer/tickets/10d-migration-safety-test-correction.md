# Ticket 10d: Migration safety test correction

## Goal

Update the migration-safety tests so they exercise the real legacy fallback bridge from ticket 10c instead of simulating legacy behavior with custom registry renderers.

## Scope

- Update `src/ui/workspace/page_layout/renderer/tests.rs`.
- Keep the existing migration-safety test module and test names.
- Replace the fake "legacy" registry renderers in the migration-safety fixtures with actual unmigrated widget kinds that rely on the fallback bridge.
- Keep the shared-contract fixture in the same plan so the tests still prove coexistence between migrated and unmigrated widgets.
- Ensure the tests assert the outcome of the real dispatch behavior:
  - registered widgets still render through the registry
  - unregistered widgets render through the fallback bridge
  - unsupported widgets still fail with a clear error
- Do not introduce a new test module; extend the existing migration-safety tests in place.

## Checklist

- [ ] Remove the custom registry-backed "legacy" stand-ins from the migration-safety fixtures.
- [ ] Update the fixtures to use at least one actual unmigrated widget kind.
- [ ] Keep at least one migrated widget in the same plan so coexistence is still tested directly.
- [ ] Update the assertions so they prove the fallback bridge is being exercised.
- [ ] Add doc comments on any new helpers used by the revised fixtures.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Keep these tests and update their expectations:
  - `migration_safety_integration_keeps_legacy_preview_and_pdf_paths_available`
  - `migration_safety_integration_allows_shared_and_legacy_paths_to_coexist`
  - `migration_safety_integration_does_not_force_an_all_at_once_widget_migration`
- Expected behavior:
  - the tests no longer register custom stand-in renderers for the widgets that are meant to exercise legacy fallback
  - the plan still renders successfully when one widget is handled by the shared registry and another is handled by the legacy fallback bridge
  - the tests fail if the fallback bridge regresses back to an error-only stub

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
