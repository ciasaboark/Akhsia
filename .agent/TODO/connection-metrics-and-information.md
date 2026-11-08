# Connection storage, metrics, and information dialog

Future enhancement wishlist for replacing connection-profile persistence with
an application-owned database and exposing useful connection history.

## Application database

- Add an application-owned SQLite database stored alongside the existing
  per-user application data.
- Define a schema version and migration mechanism for the application database.
- Store connection definitions in the application database instead of the
  `connection_profiles` field in `preferences.json`.
- Migrate existing connection definitions from `preferences.json` without
  losing credentials, descriptions, schemas, or connection-specific fields.
- Keep ordinary UI preferences in `preferences.json`; use the database for
  structured, historical, or frequently updated data.

## Connection metrics

- Record connection attempts, successful connections, failures, disconnects,
  and reconnects.
- Record connection start and end timestamps and calculate connected duration.
- Record the most recent connection error.
- Record query totals, successful queries, failed queries, and cancelled
  queries per connection.
- Record total and average query duration.
- Record rows returned.
- Record bytes transmitted and received when the backend provides reliable
  values.
- Record the last query time and last successful query time.
- Preserve enough event history to support useful recent-activity information
  without allowing unbounded database growth.
- Decide whether metric timestamps should use UTC and define retention and
  aggregation rules.

## Connection menu and information dialog

- Replace the separate Connect and Disconnect menu entries with one dynamic
  entry: show `Disconnect` when connected and `Connect` otherwise.
- Keep `Connection Info` available for the active connection.
- Add an inline connection-information dialog showing:
  - Name and description.
  - Current status and connected-since time, or `Not connected`.
  - Host/database/warehouse/schema details when applicable, without exposing
    secrets.
  - Recent connection activity and the last error.
  - Long-term query and data-transfer metrics.
- Allow the user to clear the stored metrics for the selected connection.
- Confirm the clear operation and make clear that it does not delete the
  connection definition or alter the remote database.
- Refresh the dialog when connection state or metrics change.

## Compatibility and safety

- Ensure editing, importing, exporting, cloning, and deleting connections
  operate on the new storage location.
- Never persist passwords or other secrets in the metrics tables.
- Handle a missing, corrupt, or unavailable application database gracefully.
- Add migrations and tests for existing `preferences.json` files and for
  clearing metrics.
