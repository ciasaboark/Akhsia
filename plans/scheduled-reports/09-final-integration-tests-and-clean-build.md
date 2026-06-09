# Ticket 09: Final Integration Tests and Clean Build

Expected end state: the scheduled reports feature is fully wired, the tests
cover the user-facing paths, and the tree builds and tests cleanly again.
This ticket must end with a clean `cargo build` and `cargo test`.

Target files:

- Any file touched by the earlier tickets that still needs final glue or
  cleanup
- `README.md` in this folder if the ticket list needs a final status update

Checklist:

- [ ] Fix any remaining compile errors from the earlier tickets.
- [ ] Fix any remaining test failures from the earlier tickets.
- [ ] Add the final end-to-end tests for schedule creation, runtime execution,
      history display, and notification preferences.
- [ ] Update the ticket checklist statuses in this folder.
- [ ] Run `cargo build`.
- [ ] Run `cargo test`.

Final verification requirements:

- The scheduler feature should compile cleanly end to end.
- The query queue should still prioritize manual work over retry work over
  scheduled work.
- A scheduled report should be able to:
  - load the live report file
  - validate prompt values
  - queue the report queries
  - export the result
  - persist the run history
  - update the next run time
- The UI should still expose the schedule manager and notification settings.

Tests to add or complete:

- `schedule_management_window_opens_from_the_shell`
  - Assert the menu command opens the schedule manager window.
- `scheduled_report_history_shows_attempt_rows_in_order`
  - Assert the history view shows attempts newest-first within each plan.
- `notification_settings_round_trip_through_preferences`
  - Assert the scheduled reports notification settings persist.
- `scheduled_report_end_to_end_smoke_test`
  - Assert a representative scheduled run can move through validation,
    execution, export, and history recording without panicking.

Implementation guidance:

- This is the cleanup and green-build gate.
- If any earlier ticket left an intentional temporary break, fix it here.
- Do not leave the tree in a known-broken state when this ticket is complete.
