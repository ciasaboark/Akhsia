# Ticket 02: Scheduling Time, Recurrence, and Filename Helpers

Expected end state: the pure helper modules in `src/scheduling/` exist and can
compute local schedule times, recurrence windows, and filename templates
without touching the app shell or SQLite. This ticket should end with a clean
`cargo build` and `cargo test`.

Target files:

- `src/scheduling/mod.rs`
- `src/scheduling/time.rs`
- `src/scheduling/recurrence.rs`
- `src/scheduling/template.rs`

Checklist:

- [ ] Add the `src/scheduling` module root and re-exports.
- [ ] Implement the local-time conversion helpers.
- [ ] Implement recurrence math for daily, weekly, monthly, and every-N-days
      schedules.
- [ ] Implement filename templating with the required tokens.
- [ ] Enforce safe filename and path-segment validation.
- [ ] Add unit tests for each helper module.
- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

Exact helper requirements:

- `src/scheduling/time.rs` must define:
  - `current_local_schedule_datetime() -> Result<ScheduleDateTime, String>`
  - `schedule_datetime_from_glib(datetime: glib::DateTime) -> ScheduleDateTime`
  - `schedule_datetime_to_glib(value: ScheduleDateTime) -> Result<glib::DateTime, String>`
  - `schedule_datetime_to_utc_timestamp(value: ScheduleDateTime) -> Result<i64, String>`
  - `utc_timestamp_to_schedule_datetime(timestamp_utc: i64) -> Result<ScheduleDateTime, String>`
- `src/scheduling/recurrence.rs` must define:
  - `next_occurrence_after(recurrence: &ScheduleRecurrence, after: ScheduleDateTime) -> Option<ScheduleDateTime>`
  - `occurrences_between(recurrence: &ScheduleRecurrence, start_exclusive: ScheduleDateTime, end_inclusive: ScheduleDateTime, max_count: usize) -> Vec<ScheduleDateTime>`
  - `summarize_recurrence(recurrence: &ScheduleRecurrence) -> String`
- `src/scheduling/template.rs` must define:
  - `default_filename_template(report_path: &Path, format: ScheduleExportFormat) -> String`
  - `validate_filename_template(template: &str, context: &ScheduleTemplateContext) -> Result<(), String>`
  - `render_filename_template(template: &str, context: &ScheduleTemplateContext) -> Result<PathBuf, String>`
  - `template_uses_schema_token(template: &str) -> bool`
  - `sanitize_path_segment(segment: &str) -> Result<String, String>`
  - `resolve_token(token: &str, context: &ScheduleTemplateContext) -> Result<String, String>`

Behavior rules:

- The only filename tokens are:
  - `{year}`
  - `{month}`
  - `{day}`
  - `{hour}`
  - `{minute}`
  - `{second}`
  - `{schema}`
- Token names are lowercase and case-sensitive.
- Templates are always relative to the selected base path.
- Templates may contain subfolders.
- Reject absolute paths, empty path segments, `.` segments, `..` segments,
  invalid host-OS path characters, whitespace-only segments, and non-ASCII
  schema values.
- Tokens must never expand to empty strings, separators, `.` or `..`.
- If the template omits an extension, append the selected export extension.
- If the template includes an extension, it must match the selected export
  extension case-insensitively.
- `ScheduleTemplateContext.schema_name` is required when `{schema}` appears in
  the template.

Implementation guidance:

- Keep the helper functions pure or boundary-only.
- Do not add SQLite or app-shell dependencies in this ticket.
- DST behavior should be handled by the local-time conversion helpers and the
  recurrence logic, not by the UI.

Tests to add:

- `current_local_schedule_datetime_returns_a_real_local_time`
  - Assert the helper returns a valid local `ScheduleDateTime`.
- `daily_recurrence_returns_next_day_when_time_has_passed`
  - Assert a daily schedule advances to the next day once its time has passed.
- `weekly_recurrence_picks_the_next_matching_weekday`
  - Assert weekly recurrence picks the next configured weekday.
- `monthly_recurrence_clamps_to_last_day_of_short_months`
  - Assert a schedule for the 31st clamps correctly for shorter months.
- `occurrences_between_returns_missed_runs_in_chronological_order`
  - Assert backfilled occurrences are returned oldest-to-newest and respect the cap.
- `default_filename_template_uses_report_stem_and_export_extension`
  - Assert a report named `sales.akh` defaults to `sales.xlsx` when exporting XLSX.
- `render_filename_template_expands_all_supported_tokens`
  - Assert the year/month/day/hour/minute/second tokens render from the reference time.
- `render_filename_template_rejects_invalid_schema_values`
  - Assert whitespace-only and non-ASCII schema values fail validation.
- `validate_filename_template_rejects_absolute_and_parent_paths`
  - Assert absolute paths and `..` segments fail validation.

Verification:

- Run `cargo build`.
- Run `cargo test`.
