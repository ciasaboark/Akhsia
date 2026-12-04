# 12 Connection, template, scheduler and settings tools

DESIGN section 7 rules for sensitive values, unsetting on write, settings opt-in.

## Done

* Settings (`tools/settings.rs`): only keys in `setting_keys.rs`. Settings without a Preferences row (freeze header,
  row numbers, minimap visibility) are not listed.
* Connections (`tools/connections.rs`): redaction, rejection of sensitive writes, every write empties sensitive
  values. New connections are read-only, with the SQLite or an installed ODBC driver. Reverting restores passwords
  only until the app closes (they are never written to the change records). Connection schemas cannot be edited.
* Templates (`tools/templates.rs`): none open in an editor. Templates made from a page set lose queries and linked
  images.
* Jobs (`tools/jobs.rs`): making, enabling, changing an enabled job and running one apply the run safety checks to
  the report (the kept copy for existing jobs). Switching a job off is always allowed. A new job writes beside its
  report file; the assistant only names the file and cannot change folders, overwrite policy or export type. A
  deleted job can be restored while the copy of its report has not been cleaned up; run history is lost.
