# Scheduled Reports Ticket Plan

This folder contains the ticketed implementation plan for scheduled report
execution, shared query throttling, schedule persistence, and the schedule
management UI.

Work exactly one ticket file at a time, in order.

Rules:

- Read the lowest unchecked ticket first and implement only that ticket.
- Do not start a later ticket before the current ticket is complete.
- Keep the ticket files and this README in sync.
- Do not add dependencies unless the ticket explicitly allows it.
- Add or update type/function header comments for every new type and function.
- If a ticket says `cargo build` and `cargo test` should pass, run both before
  finishing that ticket.
- If a ticket says the tree may be temporarily non-compilable, do not try to
  force a clean build until a later milestone ticket says to do so.
- If the source plan and a ticket disagree, follow the ticket.

Milestones:

- Tickets `01` through `05` are compile-safe checkpoints and should end with a
  clean `cargo build` and `cargo test`.
- Tickets `06` through `08` are integration tickets that may leave the tree in
  a temporarily broken state; do not expect a clean build from those tickets
  unless the ticket itself says otherwise.
- Ticket `09` is the final cleanup and verification milestone and should end
  with a clean `cargo build` and `cargo test`.

Active task list:

- [ ] `01-schedule-state-types.md`
- [ ] `02-scheduling-time-recurrence-and-template-helpers.md`
- [ ] `03-scheduling-report-validation-and-executable-query.md`
- [ ] `04-scheduling-store-and-sqlite-schema.md`
- [ ] `05-query-queue-refactor-and-direct-results.md`
- [ ] `06-scheduling-execution-planning.md`
- [ ] `07-scheduled-report-runtime-integration.md`
- [ ] `08-scheduled-report-ui-and-preferences.md`
- [ ] `09-final-integration-tests-and-clean-build.md`

Required order:

1. `01-schedule-state-types.md`
2. `02-scheduling-time-recurrence-and-template-helpers.md`
3. `03-scheduling-report-validation-and-executable-query.md`
4. `04-scheduling-store-and-sqlite-schema.md`
5. `05-query-queue-refactor-and-direct-results.md`
6. `06-scheduling-execution-planning.md`
7. `07-scheduled-report-runtime-integration.md`
8. `08-scheduled-report-ui-and-preferences.md`
9. `09-final-integration-tests-and-clean-build.md`

Notes:

- The shared queue rename from `src/query_execution/schedule.rs` to
  `src/query_execution/query_queue.rs` happens in ticket `05`.
- The runtime scheduler engine is split across tickets `06` and `07`.
- The UI work is isolated in ticket `08`.
- Ticket `09` is the first point where the whole feature should be expected to
  build and test cleanly again.
