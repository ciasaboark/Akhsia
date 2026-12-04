# 09 Approval cards, change records and revert

DESIGN sections 5 and 6, including diff and change-list widgets, per-turn review and revert, conflict handling.

## Notes

* Editing tools are made with `Tool::edit`: they return a `Plan` of values to write to `Target`s. Approval, the
  staleness check, the record and reverting then need nothing more from the tool. A new kind of thing to change is a
  new `Target` with its read and write in `tools/changes.rs`.
* A pending request is checked every 700 ms and expires when its plan or targets differ.
* Records are in `ai_changes` (migration 4), are pruned and cleared with the audit log, and can be reviewed from the
  panel's overflow menu. `edit_report` is the first editing tool.
* A reverted report still counts as having unsaved changes.
