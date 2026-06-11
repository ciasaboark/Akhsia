# Ticket 10f: Migration safety content assertions

## Goal

Strengthen the migration-safety tests so they assert the actual content produced by the real legacy fallback bridge rather than only checking that some operations were recorded.

## Scope

- Update `src/ui/workspace/page_layout/renderer/tests.rs`.
- Keep the existing migration-safety test module and fixture structure.
- Update the fixtures so they exercise the real fallback bridge output from ticket 10e.
- Add assertions that verify the rendered content for the migrated widget and the unmigrated widget in the same plan.
- Keep at least one migrated widget and one unmigrated widget in the same plan so coexistence is still covered.
- Keep the tests backend-neutral and focused on the render result and draw-operation content.

## Checklist

- [ ] Update the migration-safety fixtures to assert actual rendered output content.
- [ ] Keep the shared widget and fallback widget in the same plan.
- [ ] Assert that the unmigrated widget renders through the fallback bridge using meaningful draw operations.
- [ ] Assert that the migrated widget still renders through the shared registry path.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Update these tests:
  - `migration_safety_integration_keeps_legacy_preview_and_pdf_paths_available`
  - `migration_safety_integration_allows_shared_and_legacy_paths_to_coexist`
  - `migration_safety_integration_does_not_force_an_all_at_once_widget_migration`
- Expected behavior:
  - the tests assert the content emitted by the fallback bridge, not just the number of operations
  - the tests verify the migrated widget and the unmigrated widget each produced their expected output
  - the tests fail if the fallback bridge only emits placeholders again

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
