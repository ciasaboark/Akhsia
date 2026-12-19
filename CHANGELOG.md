# Changelog

What has changed in each version of Akhsia.

## Unreleased

- On Windows, Help › Manual, the About window's website link, the update notice's changelog link, the AI assistant's
  sign-in page, the templates folder and export folders open again. They failed with "Failed to execute helper
  program". The templates folder now says so when it cannot be opened.
- The Windows portable version can update itself. The update was refused with "the update does not contain
  Akhsia.exe", because the download keeps the program in an Akhsia folder.
- New AI assistant commands: /model, /connection, /reasoning and /thinking list the choices in the composer, with the
  current one checked; /usage shows the tokens used today and this month; /revoke forgets every remembered approval.
- The AI assistant shows the thinking of models on OpenAI-compatible servers, such as Ollama, LocalAI, llama.cpp,
  vLLM and LM Studio. Where the server says which models can think, as LocalAI does, those models offer reasoning
  levels; other models are never sent one.
- A clearer Show Prompt icon in the toolbar, easier to read at small sizes.
- The toolbar's file buttons are in the usual order, New, Open, Save, Close, and Close, Edit Report and Refresh
  Data are enabled only while a report is open.
- Akhsia's log records more of what happens: reports opened, saved and closed, queries, exports, printing,
  connection tests, scheduled runs and the AI assistant's turns, with the time of each line. Passwords, keys and
  tokens are kept out of it. Crash reports and usage statistics leave out the names of connections and reports, file
  paths and secrets.

## 1.0.1

- Opening the docked AI assistant panel no longer shrinks the main view. The window keeps its size, and the panel's
  width is no longer counted wrongly when the window size is saved.
- The Show Prompt toolbar button has its own icon.
- Help › Manual opens the user manual in your web browser.

## 1.0.0

Initial release.

- Connections to SQLite files and to other databases through ODBC, with support for database schemas. Connections can
  be exported to a file and imported on another computer.
- Reports with SQL queries and prompts that ask for values each time a report runs.
- Safe Mode, which runs only queries that read data.
- A table layout of query results, with number, date and time formats.
- Page sets with text, report title, database name, page number, current date, line, image, watermark, query table and
  chart widgets. Query tables continue across pages.
- Line, area, bar, horizontal bar, histogram, pie, funnel, heatmap, treemap, radar, waterfall, gauge and scatter charts.
- Templates made from page sets.
- Printing, and export to PDF, Excel and CSV.
- Scheduled reports, with Akhsia running in the notification area.
- Import of Cognos Impromptu reports.
- An optional AI assistant, off by default, that works with Claude, OpenAI and Ollama and asks before it changes or
  runs anything.
- Update checks at startup, with automatic installation.
- Windows installer, Windows portable folder and Linux AppImage.
