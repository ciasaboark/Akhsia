# Ticket 004: Query UUID migration and report upgrade path

## Goal

Add persisted UUID identity to report queries and upgrade older `.akh` files by generating UUIDs for legacy queries that do not already have one.

## Scope

- Add a persisted UUID field to the report query model in the `.akh` file format.
- Store the UUID as a serialized string on `ReportQuery` so it survives save/load round trips cleanly.
- Bump the report file version so the new field can be upgraded cleanly.
- Generate a UUID when a new query is first created.
- Preserve existing UUID values when loading or saving upgraded reports.
- Upgrade older reports by assigning UUIDs to queries that do not already have one.
- After this ticket lands, switch the query diff/reconciliation path from query names to query UUIDs.

## Types and helpers

- Add `query_uuid: Uuid` to `ReportQuery` and keep it required in the in-memory model.
- Derive or preserve `Serialize` and `Deserialize` on `ReportQuery` so the UUID is written as part of the report body.
- Update `ReportQuery::default_from_legacy` to accept a UUID or add a `default_from_legacy_with_uuid(query_uuid, ...)` constructor that does.
- Add a new persisted file wrapper and report body pair for the bumped format, following the existing `AkhFileV5` / `AkhFileV6` pattern:
  - `AkhFileV7`
  - `ReportBodyV7`
- Add a new imported-body struct for the older format that can synthesize `ReportQuery` values with generated UUIDs during upgrade:
  - `StoredReportBodyV6Imported`
- Add an upgrade helper that walks the imported query list and fills any missing UUIDs before the report is returned to the in-memory model.
- Bump `CURRENT_REPORT_FORMAT_VERSION` and teach `import_report` / `save_report` about the new versioned body types.
- Preserve query ordering exactly as read from disk.
- Keep UUID generation inside the model/import layer, not in the UI.

## Files likely involved

- `src/state/report_definition.rs`
- `src/report_storage.rs`
- `src/ui/new_report_dialog.rs`

## Checklist

- [ ] Add the query UUID field to the report model.
- [ ] Bump the file-format version and wire the upgrade path.
- [ ] Generate UUIDs for new queries and legacy queries without one.
- [ ] Preserve UUIDs across save/load cycles.
- [ ] Add doc comments on the new field and upgrade helpers.
- [ ] Commit the changes after verification.

## Tests

- Add regression tests that verify:
  - new queries receive a UUID
  - upgraded reports backfill UUIDs for legacy queries
  - existing UUIDs survive a load/save round trip
  - the file upgrade path preserves query order and other existing metadata

## Verification

- `cargo test state::report_definition -- --nocapture`
- `cargo test report_storage -- --nocapture`

## Commit

- Commit after the ticket passes verification.
