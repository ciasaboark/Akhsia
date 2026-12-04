# 11 Run, export and data tools

Run (with the two safety checks), export to a user-chosen location, result summaries and rows (off by default),
redacted and rendered page inspection.

## Done

* `tools/run.rs`: `run_report` refuses a report flagged unsafe, then any query not known to only read, before asking;
  the main window checks once more before starting. Prompt values are entered by the user in the app's own window.
  `export_report` only opens the export window; the user chooses format and place.
* `tools/data.rs`: `summarize_results`, `read_results` and `inspect_rendered_page` are off by default and ask first.
  `inspect_redacted_page` blanks table values, charts and pictures (`Content::Picture`), shows headers and leaves
  database names out. Both page tools return a layout description and a picture of one sheet.
* The turn loop leaves pictures out for models known not to take images.
* Tried in the app on a private display: run, export window, redacted page.
