# 10 Editing tools: reports, queries, prompts, page sets

Includes the unsafe-SQL rejection for edits and new page-set-level undo support.

Also `get_widget_reference` (read-only): what each widget accepts. Keep real linked image paths when a widget comes
back with its folder hidden. Editing queries must not run them.

## Notes

* New targets: whole report (create only), query, prompt, page set with its widgets. `Tool::act` is the form for a
  gated tool that does something that cannot be reverted; `save_report` is the first, and ticket 11 uses it.
* `save_report` only saves over the file a report already has. The assistant never chooses a path, and cannot link
  an image to a file.
* A change made from outside rebuilds the report view (`outside_revision`), and joins the undo history of the open
  page editor as one step. Query, prompt and report setting changes have no editor history; Revert covers them.
* Undo and redo in the page editor now also refresh the widget list.
* Seen during UAT, existing behaviour, left alone: adding a widget from the editor's + menu is not recorded in the
  undo history.
* To check in ticket 14: the chat may stop a few pixels short of the end when the changes card appears.
