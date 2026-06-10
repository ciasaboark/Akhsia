# Ticket 08: Scheduled Report UI and Preferences

Expected end state: the schedule management window, editor, history view,
filename preview, and notification settings UI exist and are wired into the
shell. This ticket may leave the tree temporarily non-compilable because the
final cleanup ticket will do the compile/test pass, so do not run `cargo build`
or `cargo test` unless the ticket says the build is still expected to pass.

Target files:

- `src/ui/manage_scheduled_reports.rs`
- `src/ui/manage_scheduled_reports/editor.rs`
- `src/ui/manage_scheduled_reports/history.rs`
- `src/ui/manage_scheduled_reports/filename.rs`
- `src/ui/preferences_window.rs`
- `src/ui/menu_bar.rs`

Checklist:

- [ ] Add the master schedule list window.
- [ ] Add the schedule editor window.
- [ ] Add the run-history window.
- [ ] Add filename preview and validation to the editor.
- [ ] Add the prompt-value editing controls.
- [ ] Add the schema selector when the report uses `??schema??`.
- [ ] Add the report-picker flow for missing or moved `.akh` files.
- [ ] Add the notification settings tab and scheduled reports section.
- [ ] Add the scheduled reports menu item.

Exact UI requirements:

- `show_manage_scheduled_reports_window(...)` opens the list of schedules.
- `show_schedule_editor_window(...)` opens the add/edit dialog for one schedule.
- `show_schedule_history_window(...)` opens the attempt history for one schedule.
- The editor must show:
  - the live report file path
  - the current saved prompt values
  - the schema selector when the current report uses `??schema??`
  - the filename preview
  - the recurrence controls
  - the retry controls
  - the missed-run controls
  - the output base path and filename template
- The editor must show these status banners:
  - `Report loaded and current saved prompt values can be rendered`
  - `Report loaded but the saved prompt values are no longer valid`
  - `Report file missing or unreadable`
- The schedule list must show these visible attention states:
  - `Missing report`
  - `Prompt mismatch`
  - `Invalid schema`
  - `Invalid filename`
- The history view must group attempts by planned occurrence, newest first,
  with retries nested under their occurrence and skipped rows shown inline.

Preferences requirements:

- Add a `Notifications` tab to the app settings.
- Add a `Scheduled Reports` section with checkboxes for:
  - scheduled report starting
  - scheduled report completed
  - scheduled report failed
- Defaults:
  - starting = unchecked
  - completed = unchecked
  - failed = checked

Implementation guidance:

- Keep the UI state shape explicit and simple.
- Do not add any new runtime scheduling logic in this ticket.
- Let the final cleanup ticket fix any remaining compile or wiring issues.

Tests to add:

- UI smoke coverage can be manual for this ticket if the existing UI test
  harness is too heavy.
- If you add automated tests, keep them focused on widget state and preference
  round-tripping.

Verification:

- Do not run `cargo build` or `cargo test` unless the implementation is kept
  compile-safe by design.
