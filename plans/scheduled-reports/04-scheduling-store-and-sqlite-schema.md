# Ticket 04: Schedule Store and SQLite Schema

Expected end state: the schedule store exists as a SQLite-backed repository for
schedule definitions, run attempts, and runtime state updates. This ticket
should end with a clean `cargo build` and `cargo test`.

Target files:

- `src/scheduling/store.rs`
- `src/scheduling/mod.rs`

Checklist:

- [ ] Add the `ScheduleStore` type and its connection-opening helpers.
- [ ] Create the SQLite schema on open.
- [ ] Implement schedule CRUD methods.
- [ ] Implement run-attempt history methods.
- [ ] Implement runtime-state updates.
- [ ] Serialize prompt values in a stable canonical key order.
- [ ] Add round-trip tests for schedules and attempts.
- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

Exact store requirements:

- `ScheduleStore` must provide:
  - `open() -> Result<Self, String>`
  - `open_at(path: PathBuf) -> Result<Self, String>`
  - `list_summaries(&self) -> Result<Vec<ScheduleSummary>, String>`
  - `load_schedule(&self, schedule_id: u64) -> Result<ScheduleDefinition, String>`
  - `load_attempts(&self, schedule_id: u64) -> Result<Vec<ScheduleRunAttemptRecord>, String>`
  - `upsert_schedule(&self, schedule: &ScheduleDefinition) -> Result<u64, String>`
  - `delete_schedule(&self, schedule_id: u64) -> Result<(), String>`
  - `record_attempt_started(&self, attempt: &ScheduleRunAttemptRecord) -> Result<i64, String>`
  - `record_attempt_finished(&self, attempt_id: i64, attempt: &ScheduleRunAttemptRecord) -> Result<(), String>`
  - `record_attempt_skipped(&self, attempt: &ScheduleRunAttemptRecord) -> Result<i64, String>`
  - `update_runtime_state(&self, schedule_id: u64, runtime: &ScheduleRuntimeState) -> Result<(), String>`
- The SQLite file name must be `scheduled_reports.sqlite3`.
- Portable builds must store the database beside the executable.
- Normal installs must store the database in `ProjectDirs::data_local_dir()`.
- Open SQLite with foreign keys enabled, a busy timeout, and WAL mode.
- Create these tables on open:
  - `scheduled_reports`
  - `scheduled_report_run_attempts`
- `scheduled_reports` must store the persisted schedule definition and last-run summary.
- `scheduled_report_run_attempts` must store every attempt, failed attempt,
  and skipped backfill occurrence.
- `prompt_values_json` must be written as a canonical JSON object with keys
  sorted in ascending ASCII order.

Exact table shape:

- `scheduled_reports` columns:
  - `id integer primary key autoincrement`
  - `name text not null`
  - `enabled integer not null`
  - `report_path text not null`
  - `selected_schema text null`
  - `prompt_values_json text not null`
  - `recurrence_json text not null`
  - `retry_policy_json text not null`
  - `missed_run_policy text not null`
  - `output_json text not null`
  - `next_run_at_utc integer null`
  - `last_planned_run_at_utc integer null`
  - `last_run_started_at_utc integer null`
  - `last_run_finished_at_utc integer null`
  - `last_run_status text null`
  - `last_run_message text null`
  - `last_output_path text null`
  - `created_at_utc integer not null`
  - `updated_at_utc integer not null`
- `scheduled_report_run_attempts` columns:
  - `id integer primary key autoincrement`
  - `schedule_id integer not null references scheduled_reports(id) on delete cascade`
  - `planned_for_utc integer not null`
  - `attempt_number integer not null`
  - `origin text not null`
  - `started_at_utc integer not null`
  - `finished_at_utc integer null`
  - `status text not null`
  - `retryable integer not null`
  - `warning_message text null`
  - `error_message text null`
  - `output_path text null`
  - `resolved_filename text null`
  - `resolved_schema text null`
  - `prompt_values_json text not null`
- Add the enabled-next-run and history-order indexes from the source plan.

Implementation guidance:

- Use `serde_json` for the structured JSON columns.
- Keep the store independent from the app shell.
- Do not add a migration framework in this ticket.

Tests to add:

- `schedule_store_creates_tables_and_indexes_on_open`
  - Assert a missing database file is created with the schedule and history
    tables.
- `schedule_store_round_trips_schedule_definition_and_prompt_values`
  - Assert a schedule persists and reloads with its prompt values and settings.
- `schedule_store_round_trips_multiple_attempt_records`
  - Assert multiple attempts persist and reload in the correct order.
- `schedule_store_serializes_prompt_values_with_stable_key_order`
  - Assert the stored JSON key order is canonical regardless of `HashMap`
    insertion order.
- `schedule_store_orders_run_history_by_time_then_id`
  - Assert newest-first ordering is deterministic.

Verification:

- Run `cargo build`.
- Run `cargo test`.
