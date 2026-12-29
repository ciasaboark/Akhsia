# Changelog

What has changed in each version of Akhsia.

## Unversioned

- Applying changes to a report now runs only the queries that were added or changed. The others keep their data, and Refresh still runs every query.
- Answering a report's prompts again, or choosing another schema, now runs only the queries that it affects.
- Your prompt answers are now kept when you edit a report, unless you change the prompt itself.
- The time in the status bar is now when the query you are looking at last ran.
- Fixed a bug where results could briefly appear under the wrong query after queries were removed or reordered.
- Fixed a bug where the main window sometimes reopened from the system tray when the desktop changed between light and dark themes.
- Fixed a bug where the window could stop responding while a report was open or running.
- Fixed a bug where the progress indicators stood still while a report's queries were running.
- Allowing the AI assistant to run a report for the next 2 minutes now stays in effect after query edits that you also allow.
- The AI assistant's chat now says why a permission ended early.
- Fixed a bug where the AI assistant could not see attached images or pictures of pages through an OpenAI-compatible connection.
- Fixed a bug where a picture that the AI provider did not accept stopped the assistant's conversation.
- Fixed a bug where the page set view jumped to another page set while the AI assistant was editing a report.
- The page set view now keeps its zoom and scroll position when the AI assistant edits a report or its data is refreshed.
- Fixed a bug where a report could reopen on the wrong page set when several reports had been open.
- Added an option to show when each message in the AI assistant's chat was written.
- Added an option to show how long the AI assistant's responses, tool calls and whole turns took.
- Added an "Inspect database" permission that lets the AI assistant read a database's tables and columns for 2 minutes without asking each time.
- The AI assistant can now see the types of columns, and tell tables from views, in SQLite databases.
- The AI assistant can now read the tables and columns of databases other than SQLite.
- The AI assistant can now read long lists of tables and columns page by page, instead of only the beginning.
- The AI assistant can now search a database's table and column names.
- Long conversations with the AI assistant now use less memory and stay responsive.
- Fixed a bug where a number in a list could be split over two lines in the AI assistant's chat.
- You can now select and copy text across several messages in the AI assistant's chat, your own included.
- Added "Copy with Formatting" to the AI assistant's chat. It copies as Markdown, says who wrote what, and includes the tool calls in between.
- Added a right-click menu to the table layout for selecting and copying.
- Images you attach in the AI assistant's chat are now sent along with your message, so the model sees them right away.
- Fixed a bug where images were lost from a message to the AI assistant that was taken back before it was sent.
- Ctrl+Shift+A now selects a whole table with its headers.
- Fixed a bug where a scrolled table could jump back to the top when you clicked it.
- Fixed a bug where copying many rows from a table took far longer than it should.
- The AI assistant's chat now shows how many characters were copied.
- Fixed a bug where Ctrl+C and Ctrl+A in the docked AI assistant's chat copied and selected the report's cells instead of the chat's text.
- Fixed a bug where the template windows could freeze while the application was busy, for example with a scheduled report.
- The template manager and the new page set view now say when your templates could not be read, with a button to try again. They used to look empty.
- You can now keep working in the template editor while a template is being saved.
- Fixed a bug where the window could freeze while the AI assistant was used and the application was busy, for example with a scheduled report.
- The AI assistant's audit log, list of changes and connection settings now say when they could not be read, with a button to try again. They used to look empty.
- The page set view now shows all of a report's page sets in one continuous list. The drop-down follows the page set you are looking at, and Page Up and Page Down go on into the next page set.
- The page minimap now shows the whole report, with a line between page sets.
- Page numbers in the page set view's status line now count through the whole report, as they do when printing.
- Zooming to fit in the page set view now makes a page as large as the window allows. It used to stop at 150% and leave a lot of space around the page.
- Fixed a bug where the page set view could jump back to the first page when you clicked it.
- The SQL editor now suggests the names of tables, fields, schemas and databases for ODBC connections too, once they are connected. While they are not, a line under the editor offers to connect.
- The SQL editor now suggests names after `??schema??.`, after `database.schema.`, and for every table in a list such as `FROM a, b`.
- The SQL editor now puts quotes around suggested names that need them.
- The SQL editor's suggestions are no longer cut off after 12. Scroll the list, or use the arrow keys, Page Up and Page Down, to see the rest.
- The SQL editor suggests the fields of a table as soon as the query names it, without waiting for the list of all tables. When names load slowly or cannot be loaded, a line under the editor says which.
- The SQL editor now also suggests names that do not start with what you typed. For example, `foob`, `bar` and `fb` all find `foo_bar`. The names that fit best come first.
- The SQL editor now finds names, keywords and functions despite small typing mistakes. For example, `ordres` finds `orders`, and `lft` finds `LEFT JOIN`.
- Added a "Format SQL" button to the SQL editor. It lays a query out so that it is easy to read, and keeps comments and prompts.
- Fixed a bug where the scrollbars could cover text in the SQL editor.
- Fixed a bug where keyboard shortcuts such as Edit Report and Save did not work after opening a report and closing its prompt.
- "Insert Prompt" in the SQL editor is now an icon button on the right, beside "Format SQL".
- The SQL editor's suggestions now appear faster for databases with very many tables.
- Added "Refresh Table and Field Names" to the SQL editor's right-click menu.
- The SQL editor now suggests the functions that are built into the database, and shows the arguments of the most used ones while you type them.
- The SQL editor now suggests keywords only where they fit, together with common combinations such as `LEFT JOIN` and `GROUP BY`.
- The SQL editor now suggests tables before the query has a `FROM`.
- Added SQL variants for MariaDB, Microsoft SQL Server, Azure SQL Database, Microsoft Fabric, Oracle Database, Apache Spark SQL, Databricks, Apache Hive, Google BigQuery, IBM Db2, IBM Informix, Teradata, SAP HANA, SAP Adaptive Server, Firebird, Microsoft Access and Claris FileMaker. A new query uses the one that matches its connection.
- The page set view is much faster with long reports. Pages you scroll past quickly no longer hold up the ones you stop at, and adding a page set no longer makes the window wait.
- Pages in the page set view are now drawn at the exact size they are shown.
- The page minimap now fills in faster. It outlines each page first, and fades over to the page itself once you have been there.
- Fixed a bug where the page set view flickered and briefly showed other pages while zooming.
- Scrolling through a wide or long table is now smoother. When you scroll quickly, bars stand in for the text for a moment.
- Fixed a bug where charts could look blurry in the page set view.
- Charts are now sharp at every zoom level and in PDFs, and page sets with charts appear faster. Charts with thousands of points are still drawn from a picture.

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
