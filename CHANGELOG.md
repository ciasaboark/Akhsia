# Changelog

What has changed in each version of Akhsia.

## Unversioned

- Now remembers the last used path to export/import connections, add pictures and choose databases.
- Fixed a bug where pressing Tab in a long list of prompts could hide the title and description of the prompt you moved to.
- Fixed a bug where the date and time pickers of prompts did not start on the date and time already entered, and could replace your date with today's.
- Fixed a bug where prompts with a time format such as `h:mm a` or `H:mm` did not accept valid times.
- Fixed a bug where times with PM in query results, such as `03:20 PM`, were shown as AM.
- Date and time prompts now use the same format tokens as the rest of Akhsia, including names of months and days. Existing reports are converted when you open them.
- Added a choice of language for the names of months and days in date and time prompts.
- Added standard default times to time and date-time prompts, such as Start of Day, Noon and Current Time.
- Added an example and a button for the format reference to the formats of prompts.
- Added format tokens for weeks as counted in your region (`w`, `gg`, `e`) and for short dates (`l` to `llll`).
- Added double-clicking a prompt in a report's list of prompts to edit it.

## 1.1.0

- Added one continuous view of all the page sets in a report, with a minimap of the whole report.
- Added SQL suggestions for ODBC databases, built-in functions and common keyword combinations. They also find partly typed and mistyped words.
- Added a "Format SQL" button to the SQL editor.
- Added 17 SQL variants, including Microsoft SQL Server, Oracle Database, MariaDB, Google BigQuery, Databricks and IBM Db2.
- Added a right-click menu to the table layout for selecting and copying.
- Added selecting and copying across several messages in the AI assistant's chat, with or without formatting.
- Added options to show times and durations in the AI assistant's chat.
- Added access to the tables and columns of ODBC databases for the AI assistant, and a permission to look at them for 2 minutes without asking each time.
- Reduced the queries that run after you edit a report or answer its prompts to those that are affected.
- Reduced the time it takes to show long reports, large tables and charts.
- Changed the AI assistant's permission to run a report, so that it stays in effect after query edits that you also allow.
- Fixed a bug where charts and pages could look blurry.
- Fixed a bug where zooming to fit left a lot of space around the page.
- Fixed a bug where the page set view could jump to another page or page set, or flicker while zooming.
- Fixed a bug where a scrolled table could jump back to the top when you clicked it.
- Fixed a bug where your prompt answers were lost when you edited a report.
- Fixed a bug where valid SQLite and MySQL queries could be marked as errors.
- Fixed a bug where some keyboard shortcuts did not work after closing a report's prompt.
- Fixed a bug where the window could freeze while a report was running or Akhsia was busy.
- Fixed a bug where the AI assistant could not see images with some AI providers and local model servers.
- Fixed a bug where Ctrl+C and Ctrl+A in the docked AI assistant's chat acted on the report instead.
- Fixed a bug where the main window sometimes reopened from the system tray when the desktop's theme changed.

## 1.0.2

- Fixed a bug where links and folders would not open on Windows, including Help › Manual and the AI assistant's sign-in page.
- Fixed a bug where the portable Windows version refused to apply updates.
- Added AI assistant commands: /model, /connection, /reasoning, /thinking, /usage and /revoke.
- Fixed the AI assistant's command lists covering the text you were typing, and made them close with Escape or a click elsewhere.
- Added the model's thinking to AI assistant replies when using your own model server, such as Ollama or LM Studio.
- Replaced the Show Prompt icon with one that is easier to read.
- Reordered the toolbar buttons to the usual New, Open, Save, Close.
- Fixed toolbar buttons that need a report being available when no report was open.
- Kept passwords and personal details out of logs, crash reports and usage statistics.

## 1.0.1

- Fixed a bug where opening the docked AI assistant panel shrank the main view and saved the wrong window size.
- Gave the Show Prompt toolbar button its own icon.
- Fixed a bug where Help › Manual did not open the user manual in your web browser.

## 1.0.0

Initial release.

- Connections to SQLite files and to other databases through ODBC, with support for database schemas. Connections can be exported to a file and imported on another computer.
- Reports with SQL queries and prompts that ask for values each time a report runs.
- Safe Mode, which runs only queries that read data.
- A table layout of query results, with number, date and time formats.
- Page sets with text, report title, database name, page number, current date, line, image, watermark, query table and chart widgets. Query tables continue across pages.
- Line, area, bar, horizontal bar, histogram, pie, funnel, heatmap, treemap, radar, waterfall, gauge and scatter charts.
- Templates made from page sets.
- Printing, and export to PDF, Excel and CSV.
- Scheduled reports, with Akhsia running in the notification area.
- Import of Cognos Impromptu reports.
- An optional AI assistant, off by default, that works with Claude, OpenAI and Ollama and asks before it changes or runs anything.
- Update checks at startup, with automatic installation.
- Windows installer, Windows portable folder and Linux AppImage.
