# 08 App context, read-only tools and navigation links

Context block; read-only tools for reports, queries, prompts, page sets, columns, connections list, templates, jobs
list, setting keys; link tools; rejection of closed or missing targets.

## Notes

* Tools live in `src/assistant/tools`. They run against `AppAccess`; `src/app/assistant_access.rs` implements it for
  the main window, and `assistant/window_tools.rs` posts each call there and waits.
* A setting is known to the assistant only when listed in `tools/setting_keys.rs`. Settings without a row in
  Preferences (freeze header, row numbers, minimap visibility) are not listed yet; ticket 12 decides about them.
* Linked image paths are reduced to the file name. Editing widgets (ticket 10) must keep the real path when the model
  sends the hidden form back.
* `get_widget_reference` moved to ticket 10, where it describes what can be written.
