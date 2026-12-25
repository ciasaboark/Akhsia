# The Table Layout

The **Table Layout** shows the result of a [query](../reports/queries.md) as a table, as the database returned it. It is the layout to use when you
only need to look at the data, when you want to export it to a CSV or XLSX file, or when you want to copy values and paste
them into another program. It is also where you check that a query returns what you expect, before you design a page for it.

To show it, choose **View** > **Table Layout**, or press {{ key:table-layout }}. A report opens in the Table Layout.

![A table in the Table Layout, with row numbers and the minimap switched on](images/table-layout-features.png)

## The parts of the table

- The **column headings** show the names of the columns that the query returned.
- A column of **row selectors** runs down the left side. It shows row numbers if you have switched them on.
- The **minimap** at the right, if you have switched it on, is a small picture of the whole table. See below.
- The **query tabs** along the bottom, in a report that has more than one query, choose which query's results are shown. The
  status bar below them counts the rows of the one that you are looking at.

## Working with the data

### Selecting

You can select data in the table to copy it:

| To select | Do this |
| --- | --- |
| One cell | Select the cell. |
| A whole row | Select its row selector, on the left. |
| A whole column | Select the thin strip above its heading. |
| All the data | Select the cell in the top left corner, above the row selectors. |
| All the data and the headings | Select the cell in the top left corner twice. |

You can also right-click the table. The menu has **Select** > **All** and **Select** > **All (with Headers)**, as well as the
commands for copying, and shows the keyboard shortcuts for them. If you right-click outside the selection, what you
clicked is selected first.

### Copying

Choose **Edit** > **Copy**, or press {{ key:copy }}, to copy the selection. Then paste it into a spreadsheet or a document.
**Edit** > **Copy As** offers two other ways to copy:

- **With Formatting** ({{ key:copy-with-formatting }}) copies the values as they are displayed, with the number and date
  formats applied.
- **Raw Values** copies them exactly as the database returned them.

### Sizing columns and rows

Drag the edge of a column heading to change the width of that column, and drag the bottom edge of the heading band to change
the height of the headings. Drag the edge of a row to change the height of every row.

### Zooming

The buttons at the top of the table change its size. They zoom out and in, return the table to its original size, fit it to
the available width, or let you enter a zoom level as a percentage. You can also zoom with the mouse wheel.

### Refreshing

The table shows the data as it was when the query last ran. To run all of the report's queries again, choose
**Report** > **Refresh**, or press {{ key:refresh }}. The status bar shows when the query that you are looking at last ran.

While the queries run, **Fetching Data** shows their progress. Select **Cancel** to stop the fetch. If Akhsia has no data to
show, select **Refresh** to fetch it, answering any prompts that appear.

If a refresh fails, read the error and select **Retry** after fixing the cause. For example, check your network or VPN if the
database cannot be reached, or check the connection's file path if a SQLite database is missing. If earlier results are
available, you can close the error and return to them. Those results are from the earlier run.

## Options in the View menu

Three options in the **View** menu change how the table looks. Each is switched on or off, and Akhsia remembers the choice.

| Option | What it does |
| --- | --- |
| **Show Minimap** | Shows a small overview of the whole table at the right. It is useful for a long table: it shows where you are, and you can select a part of it to jump there. |
| **Freeze Headers** | Keeps the column headings at the top as you scroll down. It is on by default. |
| **Show Row Numbers** | Numbers the rows in the row selectors at the left. |

## Table Layout settings

The fonts, alternating row colors and minimap of the table are set in [Preferences](../preferences/index.md). See [Table Layout settings](../preferences/table-layout.md).
