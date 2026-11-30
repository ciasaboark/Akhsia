# Akhsia

Akhsia turns the data in your database into finished reports.

You connect to a database, write a query that asks for the data you need, and design the pages that show it: tables,
charts, a title, a logo. Then you print the pages, or save them as a PDF or a spreadsheet to send to someone. A report that
you need again and again can run by itself on a schedule.

## How it works

1. **Connect** to your data. Akhsia reads a SQLite file directly, and reaches other databases through ODBC.
2. **Ask** for the data with a query, written in SQL. A report can also show a prompt, which asks the reader for a value
   such as a start date each time the report runs.
3. **Design** the pages. Put tables and charts on a page, add a title and an image, and let a large table continue across
   as many pages as it needs.
4. **Share** the result. Print it, or export a PDF, an Excel workbook or a CSV file. Or schedule the report, and have the
   file waiting for you.

## What it is for

- **Reports that you make regularly.** Weekly sales, monthly statements, stock lists: design the report once, and run it
  whenever the data changes, without copying anything into a spreadsheet by hand.
- **Reports that people want to read.** The result is a designed page, with a heading, a chart and a table that fits, not a
  grid of raw rows.
- **Reports that run themselves.** A schedule produces the file at the time you choose, whether or not you are at the computer, as long as Akhsia is open.
- **Reports from the past.** Akhsia can read reports made with Cognos Impromptu, and carry their queries forward.

## Where to start

- New to Akhsia? The [tutorial](tutorial/index.md) takes about fifty minutes. You build a sales report for a small shop, from
  connecting to the data to producing a PDF and scheduling it.
- Looking for something in particular? The [user manual](manual/index.md) describes every part of Akhsia, section by
  section.
- Not installed yet? See [Installation](install/index.md).
