# Ticket 05: Query Queue Refactor and Direct Results

Expected end state: the old query-order helper has been renamed into a shared
priority queue, and the query execution backends expose direct result-returning
helpers in addition to the existing streaming APIs. This ticket should end
with a clean `cargo build` and `cargo test`.

Target files:

- `src/query_execution/schedule.rs` -> rename to `src/query_execution/query_queue.rs`
- `src/query_execution/mod.rs`
- `src/query_execution/connection_manager.rs`
- `src/query_execution/odbc.rs`
- `src/query_execution/sqlite.rs`

Checklist:

- [ ] Rename the old `schedule.rs` helper to `query_queue.rs`.
- [ ] Update the module exports to point at `query_queue.rs`.
- [ ] Add the shared priority queue type and request types.
- [ ] Give user-driven jobs higher priority than retries, and retries higher
      priority than scheduled jobs.
- [ ] Make priority affect queued dispatch order only; never preempt a running job.
- [ ] Cap the number of active jobs with `max_active_jobs`.
- [ ] Keep multi-query reports serialized one query at a time.
- [ ] Add direct result-returning helpers for SQLite and ODBC execution.
- [ ] Keep the existing event-streaming APIs intact for manual refresh.
- [ ] Add queue-focused unit tests.
- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

Exact type and function requirements:

- `src/query_execution/query_queue.rs` must define:
  - `QueryQueue`
  - `QueryQueuePriority`
  - `QueryQueueSource`
  - `QueryQueueRequest`
- `QueryQueuePriority` must contain:
  - `Manual`
  - `Retry`
  - `Scheduled`
- `QueryQueueSource` must contain:
  - `ManualReport`
  - `ScheduledReport`
  - `Retry`
- `QueryQueueRequest` must contain:
  - `report_id: u64`
  - `execution_token: u64`
  - `priority: QueryQueuePriority`
  - `source: QueryQueueSource`
  - `connection_profile: ConnectionProfile`
  - `query: ExecutableQuery`
- `QueryQueue` must provide:
  - `new(connection_manager: ConnectionManager, max_active_jobs: usize) -> Self`
  - `enqueue_report_execution(&self, request: QueryQueueRequest) -> Receiver<ReportExecutionEvent>`
  - `active_job_count(&self) -> usize`
  - `pending_job_count(&self) -> usize`
  - `cancel_report_execution(&self, report_id: u64, execution_token: u64)`
- `src/query_execution/odbc.rs` must provide:
  - `execute_query_to_result(connection_profile: &ConnectionProfile, query: &ExecutableQuery) -> Result<QueryResult, String>`
  - a private `execute_query_on_connection_to_result(...)` helper
- `src/query_execution/sqlite.rs` must provide the same direct result-returning pattern.

Behavior rules:

- Manual jobs must dispatch before retries, and retries must dispatch before
  scheduled jobs.
- The queue must be FIFO within the same priority.
- A running job may not be displaced by a later higher-priority request.
- The default `max_active_jobs` used by the application should remain `2`.
- Existing streaming APIs remain unchanged for manual refresh operations.

Implementation guidance:

- Keep the queue deterministic so tests can prove ordering.
- Do not add any scheduling UI or app-shell wiring in this ticket.

Tests to add:

- `query_queue_prioritizes_manual_jobs_over_retry_and_scheduled_jobs`
  - Assert manual work is dispatched first, then retry work, then scheduled work.
- `query_queue_keeps_fifo_order_within_the_same_priority`
  - Assert older requests at the same priority leave first.
- `query_queue_never_exceeds_the_configured_active_job_limit`
  - Assert the dispatcher respects the `max_active_jobs` cap.
- `query_queue_does_not_preempt_running_jobs`
  - Assert a later higher-priority job waits instead of displacing a running job.

Verification:

- Run `cargo build`.
- Run `cargo test`.
