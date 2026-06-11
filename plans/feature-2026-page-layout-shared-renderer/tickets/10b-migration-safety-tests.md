# Ticket 032: Migration safety tests

## Goal

Add the safety tests that prove the plan can keep main usable while widget groups are migrated onto the shared seam one at a time without using the legacy path to mask failures in already-migrated widgets.

## Scope

- Extend `src/ui/workspace/page_layout/renderer/tests.rs`.
- Add the module hook from `src/ui/workspace/page_layout/renderer/mod.rs`.
- Add fixtures that cover:
  - widgets still using the legacy preview path
  - widgets still using the legacy PDF path
  - widgets using the new shared contract
- Include at least one fixture with a migrated widget and one fixture with an unmigrated widget in the same plan so coexistence is tested directly.
- Exercise the fallback behavior from ticket 031.
- Confirm that the shared seam does not force a backend rewrite before the remaining widget tickets are complete.

## Checklist

- [ ] Create the migration-safety test module.
- [ ] Add the module hook from `renderer/mod.rs`.
- [ ] Add the migration-safety fixtures.
- [ ] Add the migration-safety tests.
- [ ] Add doc comments on the test helpers where they are not obvious.
- [ ] Commit the changes after verification.

## Tests

- File: `src/ui/workspace/page_layout/renderer/tests.rs`
- Add these tests:
  - `migration_safety_integration_keeps_legacy_preview_and_pdf_paths_available`
  - `migration_safety_integration_allows_shared_and_legacy_paths_to_coexist`
  - `migration_safety_integration_does_not_force_an_all_at_once_widget_migration`
- Expected behavior:
  - the legacy preview and PDF paths remain available while the shared seam is introduced
  - shared and legacy rendering paths can coexist in the same branch
  - already-migrated widgets do not continue to rely on the legacy path
  - the plan does not require every widget to migrate before the branch remains usable

## Verification

- `cargo test ui::workspace::page_layout::renderer::tests -- --nocapture`

## Commit

- Commit after the ticket passes verification.
