# Ticket 01: Schedule State Types

Expected end state: the schedule data model exists in `src/state/schedule.rs`,
the types serialize cleanly, and the module is re-exported from
`src/state/mod.rs`.

This ticket should stay limited to type definitions and serialization tests.
It should end with a clean `cargo build` and `cargo test`.

Target files:

- `src/state/schedule.rs`
- `src/state/mod.rs`

Checklist:

- [ ] Add the persisted schedule type `ScheduleDefinition`.
- [ ] Add the schedule output type `ScheduleOutputConfig`.
- [ ] Add the recurrence enum `ScheduleRecurrence`.
- [ ] Add the time-of-day type `ScheduleTimeOfDay`.
- [ ] Add the weekday enum `ScheduleWeekday`.
- [ ] Add the retry policy type `ScheduleRetryPolicy`.
- [ ] Add the missed-run policy enum `ScheduleMissedRunPolicy`.
- [ ] Add the export format enum `ScheduleExportFormat`.
- [ ] Add the reference-date type `ScheduleDateTime`.
- [ ] Add the templating context type `ScheduleTemplateContext`.
- [ ] Add the schedule summary type `ScheduleSummary`.
- [ ] Add the run-origin enum `ScheduleRunOrigin`.
- [ ] Add the run-status enum `ScheduleRunStatus`.
- [ ] Add the skip-reason enum `ScheduleSkipReason`.
- [ ] Add the run-attempt record type `ScheduleRunAttemptRecord`.
- [ ] Add the runtime state container `ScheduleRuntimeState`.
- [ ] Re-export the new schedule module from `src/state/mod.rs`.
- [ ] Add unit tests that prove the new types round-trip through JSON.
- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

Exact type requirements:

- `ScheduleDefinition` must contain:
  - `id: u64`
  - `name: String`
  - `enabled: bool`
  - `report_path: PathBuf`
  - `selected_schema: Option<String>`
  - `prompt_values: HashMap<String, String>`
  - `recurrence: ScheduleRecurrence`
  - `retry_policy: ScheduleRetryPolicy`
  - `missed_run_policy: ScheduleMissedRunPolicy`
  - `output: ScheduleOutputConfig`
  - `next_run_at_utc: Option<i64>`
  - `last_planned_run_at_utc: Option<i64>`
  - `last_run_started_at_utc: Option<i64>`
  - `last_run_finished_at_utc: Option<i64>`
  - `last_run_status: Option<ScheduleRunStatus>`
  - `last_run_message: Option<String>`
  - `last_output_path: Option<PathBuf>`
  - `created_at_utc: i64`
  - `updated_at_utc: i64`
- `ScheduleOutputConfig` must contain:
  - `base_path: PathBuf`
  - `file_format: ScheduleExportFormat`
  - `filename_template: String`
- `ScheduleRecurrence` must contain:
  - `Daily { time: ScheduleTimeOfDay }`
  - `Weekly { weekdays: Vec<ScheduleWeekday>, time: ScheduleTimeOfDay }`
  - `Monthly { day_of_month: u8, time: ScheduleTimeOfDay }`
  - `EveryNDays { interval_days: u32, time: ScheduleTimeOfDay }`
- `ScheduleTimeOfDay` must contain:
  - `hour: u8`
  - `minute: u8`
  - `second: u8`
- `ScheduleWeekday` must contain:
  - `Sunday`
  - `Monday`
  - `Tuesday`
  - `Wednesday`
  - `Thursday`
  - `Friday`
  - `Saturday`
- `ScheduleRetryPolicy` must contain:
  - `max_attempts: u32`
  - `initial_backoff_minutes: u32`
  - `backoff_multiplier: u32`
  - `max_backoff_minutes: u32`
- `ScheduleMissedRunPolicy` must contain:
  - `Skip`
  - `RunAll`
  - `RunOnce`
- `ScheduleExportFormat` must contain:
  - `Csv`
  - `Xlsx`
  - `Pdf`
- `ScheduleDateTime` must contain:
  - `year: i32`
  - `month: i32`
  - `day: i32`
  - `hour: i32`
  - `minute: i32`
  - `second: i32`
- `ScheduleTemplateContext` must contain:
  - `schedule_name: String`
  - `report_path: PathBuf`
  - `schema_name: Option<String>`
  - `reference_time: ScheduleDateTime`
- `ScheduleSummary` must at least include:
  - `id`
  - `name`
  - `enabled`
  - `report_path`
  - `next_run_at_utc`
  - `last_run_status`
  - `last_run_finished_at_utc`
  - `last_run_message`
- `ScheduleRunOrigin` must contain:
  - `Scheduled`
  - `Backfill`
  - `Retry`
- `ScheduleRunStatus` must contain:
  - `Running`
  - `Succeeded`
  - `Failed`
  - `Skipped`
- `ScheduleSkipReason` must contain:
  - `MissedWindow`
  - `RunOnceCollapsed`
  - `ExceededLookback`
  - `MissingReport`
  - `UnreadableReport`
  - `PromptMismatch`
  - `MissingConnection`
  - `InvalidSchemaContext`
  - `ExportFailure`
- `ScheduleRunAttemptRecord` must contain:
  - `id: i64`
  - `schedule_id: u64`
  - `planned_for_utc: i64`
  - `attempt_number: u32`
  - `origin: ScheduleRunOrigin`
  - `started_at_utc: i64`
  - `finished_at_utc: Option<i64>`
  - `status: ScheduleRunStatus`
  - `retryable: bool`
  - `warning_message: Option<String>`
  - `error_message: Option<String>`
  - `output_path: Option<PathBuf>`
  - `resolved_filename: Option<String>`
  - `resolved_schema: Option<String>`
  - `prompt_values: HashMap<String, String>`
- `ScheduleRuntimeState` is a small mutable container for the columns the
  schedule store updates after a run finishes.

Implementation guidance:

- Add comments on every public or crate-visible type and function.
- Do not add any scheduler runtime behavior in this ticket.
- Keep the new module independent from the UI and SQLite store for now.

Tests to add in `src/state/schedule.rs`:

- `schedule_definition_roundtrips_with_prompt_values`
  - Build a `ScheduleDefinition` with representative prompt values, recurrence,
    retry settings, missed-run settings, and output settings.
  - Serialize and deserialize it.
  - Assert that the prompt values and schedule fields survive the round trip.
- `schedule_summary_serializes_without_runtime_only_fields`
  - Build a `ScheduleSummary`.
  - Serialize and deserialize it.
  - Assert that the summary keeps the visible list fields and does not require
    hidden execution-only fields.

Verification:

- Run `cargo build`.
- Run `cargo test`.
