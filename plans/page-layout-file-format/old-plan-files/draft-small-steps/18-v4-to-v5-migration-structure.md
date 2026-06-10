# 18-v4-to-v5-migration-structure: Add explicit v4-to-v5 migration structure

Expected result: `cargo build` should pass after this task.

## Goal

Make older `.akh` files migrate through an explicit v5 persisted shape before converting to the runtime `ReportDefinition`.

## Target Files

- `src/report_storage.rs`

## Steps

- [ ] Add a pure `open_akh_v4_to_v5(...) -> Result<AkhFileV5, String>` migration helper.
- [ ] The migrated v5 file should use `format_version: 5`.
- [ ] The migrated layout must be `ReportLayoutV5::Table(TableLayoutV1::default())`.
- [ ] The migrated assets must be `ReportAssetsV1::default()`.
- [ ] Preserve title, description, author, safe mode, queries, selected schema, and prompts.
- [ ] Preserve preview/last-run only if the current v4 import structures already preserve them.
- [ ] Update legacy import flow to use the v4-to-v5 helper if doing so stays small and clear.
- [ ] Do not convert old reports to page layout.

## Checks

- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

## Test Notes

Add or update a unit test proving an old-format report loads with runtime table layout. Existing old-format tests are expected to pass.

