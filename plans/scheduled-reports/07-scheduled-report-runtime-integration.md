# Ticket 07: Scheduled Report Runtime Integration

Expected end state: the app can poll for due schedules, execute them through
the shared queue, persist run history, and raise notifications. This ticket
may leave the tree temporarily non-compilable because the UI work is still
separate, so do not run `cargo build` or `cargo test` unless the ticket says
the build is still expected to pass.

Target files:

- `src/app.rs`
- `src/ui/mod.rs`
- `src/ui/menu_bar.rs`
- `src/scheduling/execution.rs`

Checklist:

- [ ] Add the app inputs needed for scheduled polling and completion events.
- [ ] Add the `ScheduleStore` and `QueryQueue` fields to `AppModel`.
- [ ] Install the polling timer that checks for due schedules while the app is open.
- [ ] Add the background worker that runs one scheduled occurrence.
- [ ] Update the schedule store after each occurrence finishes.
- [ ] Queue retries, skipped occurrences, and scheduled occurrences with the
      proper priority.
- [ ] Keep disabled schedules out of the poller.
- [ ] Wire the scheduled reports command into the shell menu.
- [ ] Hook up desktop notification dispatch for start/completed/failed states.

Exact runtime requirements:

- Add `AppInput::PollScheduledReports`.
- Add `AppInput::ScheduleRunFinished(...)`.
- Add `ShellCommand::ManageScheduledReports`.
- Add `schedule_store: ScheduleStore`, `query_queue: QueryQueue`, and
  `active_schedule_run_ids: HashSet<u64>` to `AppModel`.
- Implement:
  - `poll_scheduled_reports`
  - `spawn_schedule_run`
  - `handle_schedule_run_finished`
  - `run_schedule` or the equivalent runtime entry point
- The runtime must:
  - load the live report from `report_path`
  - validate prompt values against the current report
  - validate the selected schema context
  - submit each query through the shared queue
  - export the result to the requested output file
  - record each attempt in the schedule store
  - advance `next_run_at_utc` one occurrence at a time
- Disabled schedules are ignored entirely by the poller and are not written to
  history by the poller.

Behavior rules:

- `Skip` records skipped history rows and advances to the next future occurrence.
- `RunAll` processes each missed occurrence independently.
- `RunOnce` processes only the newest missed occurrence.
- A running schedule is never preempted by a later higher-priority request.
- Retryable failures are limited to query-execution failures before export.
- Export failures are final failures.

Implementation guidance:

- This ticket may need to introduce a small runtime helper in
  `src/scheduling/execution.rs` if that keeps the app code manageable.
- Keep the UI editor and history windows out of this ticket.

Tests to add:

- `execute_scheduled_report_skips_disabled_schedules_without_recording_history`
  - Assert disabled schedules are ignored by the poller.
- `execute_scheduled_report_commits_each_missed_occurrence_independently`
  - Assert a batch of missed runs is written and advanced one occurrence at a time.
- `execute_scheduled_report_treats_export_failures_as_final_failures`
  - Assert export write failures are not retried.

Verification:

- Do not run `cargo build` or `cargo test` unless the implementation is kept
  compile-safe by design.
