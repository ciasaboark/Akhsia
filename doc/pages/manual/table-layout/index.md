# The Table Layout

The **Table Layout** shows the result of a query as a table, as the database returned it. It is the layout to use when you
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
| Everything | Select the cell in the top left corner, above the row selectors. |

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

The table shows the data as it was when the query last ran. To run the queries again, choose **Report** > **Refresh**, or
press {{ key:refresh }}. The time of the last run is in the status bar.

## Options in the View menu

Three options in the **View** menu change how the table looks. Each is switched on or off, and Akhsia remembers the choice.

| Option | What it does |
| --- | --- |
| **Show Minimap** | Shows a small overview of the whole table at the right. It is useful for a long table: it shows where you are, and you can select a part of it to jump there. |
| **Freeze Headers** | Keeps the column headings at the top as you scroll down. It is on by default. |
| **Show Row Numbers** | Numbers the rows in the row selectors at the left. |

## Table Layout settings

The appearance of the table can also be changed in the settings. Choose **Edit** > **Preferences**, or press
{{ key:preferences }}, and select **Table Layout**. These settings are about how the table is shown on the screen. They do not
change the page designs that you print or export.

| Group | Setting | What it does |
| --- | --- | --- |
| **Header Style** | **Custom Header Font** | Switch it on to choose the font, size, style and color of the column headings. When it is off, the headings use the system's font. |
| **Body Style** | **Custom Body Font** | The same for the cells of the table. |
| | **Alternate background colors** | Gives every other row a different background, which makes a wide table easier to read across. |
| **Minimap** | **Type** | **Simplified** is a vertical overview of the rows. **True layout** maps the whole table, columns as well as rows, into the minimap. |
| | **Show Diff** | Highlights the bands where the rows change. |
| | **Sensitivity** | Adjusts how readily **Show Diff** marks a change. It is available when **Show Diff** is on. |

The **Show Minimap**, **Freeze Headers** and **Show Row Numbers** options are in the View menu, because you often change them
as you work. Preferences has other sections too, which the manual describes in its own section on settings.
