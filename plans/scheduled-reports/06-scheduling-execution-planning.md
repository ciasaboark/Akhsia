# Ticket 06: Scheduling Execution Planning

Expected end state: the scheduler has pure planning helpers for missed-run
expansion, retry backoff, and per-occurrence execution planning. This ticket
may leave the tree temporarily non-compilable because the app integration comes
later, so do not run `cargo build` or `cargo test` unless the ticket explicitly
says the build is still expected to pass.

Target files:

- `src/scheduling/execution.rs`
- `src/scheduling/mod.rs`

Checklist:

- [ ] Add the execution-planning data types.
- [ ] Add the missed-run planning helpers.
- [ ] Add the retry backoff helper.
- [ ] Add tests for missed-run expansion and backoff math.
- [ ] Do not wire the helpers into `AppModel` yet.

Exact type and function requirements:

- Add a pure plan type named `ScheduleOccurrencePlan` with at least:
  - `planned_for_utc: i64`
  - `origin: ScheduleRunOrigin`
  - `skip_reason: Option<ScheduleSkipReason>`
  - `attempt_number: u32`
- Add a container type named `ScheduleRunPlan` with at least:
  - `schedule_id: u64`
  - `occurrences: Vec<ScheduleOccurrencePlan>`
- Add a runtime-error enum named `ScheduleExecutionError` with variants for:
  - missing report
  - unreadable report
  - invalid prompt values
  - missing connection
  - invalid schema context
  - export failure
- Implement:
  - `plan_missed_runs(schedule: &ScheduleDefinition, now: ScheduleDateTime) -> ScheduleRunPlan`
  - `retry_backoff_delay_minutes(policy: &ScheduleRetryPolicy, attempt_number: u32) -> u32`
  - `advance_next_run_after_occurrence(schedule: &ScheduleDefinition, processed: ScheduleDateTime) -> Option<ScheduleDateTime>`

Behavior rules:

- `RunAll` must keep only the newest 30 missed occurrences inside the one-month
  lookback window, then process those occurrences in chronological order.
- `RunOnce` must process only the newest missed occurrence and mark the older
  ones with the appropriate skip reason.
- Disabled schedules must not produce execution plans.
- Backoff must start at the initial delay, multiply each retry, and cap at the
  configured maximum delay.

Implementation guidance:

- Keep these helpers pure or nearly pure.
- Do not call the queue, the app shell, or the SQLite store yet.
- This ticket exists so the later runtime-integration ticket can stay smaller.

Tests to add:

- `plan_missed_runs_skips_disabled_schedules`
  - Assert disabled schedules return no planned occurrences.
- `plan_missed_runs_keeps_only_the_newest_thirty_missed_occurrences`
  - Assert the cap trims older misses first.
- `plan_missed_runs_marks_old_misses_as_skipped_for_run_once`
  - Assert only the newest missed occurrence is selected for `RunOnce`.
- `retry_backoff_delay_minutes_multiplies_and_caps`
  - Assert the backoff increases by the multiplier and never exceeds the cap.

Verification:

- Do not run `cargo build` or `cargo test` unless this ticket is kept
  compile-safe by the implementation.
