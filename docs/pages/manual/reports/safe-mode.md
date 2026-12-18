# Safe Mode

Akhsia is built to **read** data and present it. It is not designed to run [queries](queries.md) that add, change or delete data. **Safe Mode**
is the safeguard that keeps a report to reading, and it is switched on for every new report.

!!! danger "Do not use Akhsia to change data"

    A query that adds, updates or deletes rows runs **every time** the report refreshes: when you open it, press Refresh, answer its
    [prompts](prompts.md) again, or when a [schedule](../scheduling/index.md) runs it. A query that inserts rows will insert them again each time,
    and leave duplicates. A query that deletes or updates rows will remove or change data each time, and it cannot be taken back.

    Use the tools that were made for changing data, such as your database's own client or a script, where you decide when a change
    runs and can test it first. Switch Safe Mode off only with extreme caution, and only if you are sure what the query does.

## What Safe Mode does

While Safe Mode is on, Akhsia reads every query as SQL and **refuses** one that is not read-only. Only a query that reads data (a
`SELECT`) is accepted. Any other statement, such as `INSERT`, `UPDATE`, `DELETE`, `DROP`, `TRUNCATE` or `ALTER`, is unsafe, and so is a
`SELECT ... INTO`, which writes what it selects. A query that Akhsia cannot classify at all is also held back, since the
database's own dialect might accept it.

![An unsafe query is refused: the status line names the statement, and Apply Changes is unavailable](images/sql-safe-mode-reject.png)

- The status line under the editor says **Safety validation failed**, and names the unsafe statement.
- The first word of the statement is underlined.
- **Create Report** or **Apply Changes** is unavailable until the query is fixed.

Scheduled runs are always checked in the same way, whatever the report's own Safe Mode setting, and a query that fails the check is
not run.

## Switching Safe Mode off

**Safe Mode** is a check box at the top of the New Report and Edit Report windows. Clear it, and Akhsia no longer refuses unsafe
statements. The report is marked so that you cannot forget:

- The editor, and the rest of the report's work area, are tinted **pink**.
- Whenever the report is about to run, Akhsia shows an **Unsafe SQL** window: **Warning. Running this report may modify data**. It
  lists the SQL that will run, and the window explains that it may alter or remove data from the database, or create duplicate data.
  The **Run Anyway** button stays unavailable until you tick **I understand the risks**. **Cancel** leaves the report as it was.

![The Unsafe SQL warning, shown before a report with Safe Mode off runs](images/sql-unsafe-warning.png)

![A report with Safe Mode off, tinted pink](images/sql-unsafe-tint.png)

## Another layer: read-only connections

Safe Mode works on the query. A [read-only connection](../connections/managing-connections.md#read-only-connections) works on the
database, and is the stronger protection when the database supports it. A report that cannot write because its [connection](../connections/index.md) is
read-only is safe even if its query is not. The two together are the best protection.

## If a query is refused

A query that only reads can still be refused if Akhsia cannot understand it. Check that the **SQL Variant** above the editor matches
the database, and read the status line, which says what it could not classify. A report that only reads data should always run with
Safe Mode on.
