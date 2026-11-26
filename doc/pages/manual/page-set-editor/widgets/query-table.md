# Query Table

A **Query Table** shows the rows that a query returned, as a table on the page. It is the widget that brings the data of a
report onto its pages.

## Choosing the query

![The settings of a Query Table widget](images/widget-query-table.png)

A new Query Table has **No query assigned**. Under **Query**, choose which of the report's queries the table shows. The table
fills with that query's rows and columns at once. A report can have several queries, and each table chooses its own.

| Setting | What it does |
| --- | --- |
| **Query** | The query that the table shows. |
| **Hidden Columns** | Lists the columns that you have hidden, with a button to restore each. |
| **Alignment** and **Size** | Where the table is, and how large its frame is. |
| **Borders** | The lines around and between the cells. See below. |

## Tables that span several pages

A Query Table makes as many pages as its rows and columns need:

- When it has **more rows than fit** in its frame, the rest continue on the next page.
- When it has **more columns than fit** across the frame, the remaining columns continue on a sheet beside the first.

In the editor the pages that follow are shown beside and below the first. Zoom out, or pan the view, to see them. Page numbers
for such a table, and the sheet numbering with letters, are described under [Page Number](page-number.md).

The tutorial walks through an example, in [Spread a table over several pages](../../../tutorial/7-more-than-one-page.md).

## Styling the table

The table is made of parts that you can style: the whole table, a header cell, and a column of cells. They appear in the
**Page Components** list, under the table:

- **Header: month** is the heading of the column named *month*.
- **Column: month** is the body of that column.

Select one to see its settings.

![The settings of a header cell and of a column](images/widget-query-table-header.png)

### A header cell

| Setting | What it does |
| --- | --- |
| **Header Text** | The words in the heading. They start as the column's name. Change them to label the column as you like. |
| **Font** | The typeface, size, style (**B**, **I**, **U**) and alignment of the heading. |
| **Colors** | The **Font color** and **Background color** of the heading. |
| **Width (pt)** | How wide the column is. |

At the bottom of the settings:

| Button | What it does |
| --- | --- |
| **Apply Style to Whole Header** | Gives every heading the style of this one. |
| **Shift Left** and **Shift Right** | Move the column one place over. |
| **Hide Column** | Leaves the column out of the table. It is listed under **Hidden Columns**, where you can restore it. |

### A column of cells

![The settings of a column](images/widget-query-table-column.png)

A column has the same font and color settings as a header cell, for the cells beneath it. **Apply Style to All Body Columns**
copies this column's style to every other column.

### Data type and format

A column has a **Data** section with a **Data Type** and a **Format**. The data type is **Autodetect**, which has nothing more to set,
or one of **String**, **Number**, **Boolean**, **Date**, **Time**, **Date-Time** or **Duration**. Choosing a type shows the formats
available for it.

The first format choice is **Default**. A column set to **Default** follows the application's rules for that type, which you set in
[Formats settings](../../preferences/formats.md); the same settings format the Table Layout, where columns cannot be changed one by one. Choose another format and the column uses it instead, whatever the application
default is. The change applies to that column only.

### Borders

Select the table itself and look at **Borders**. There are four separate borders, each switched on or off, with its own color,
width and style (**Solid**, **Dashed** or **Dotted**):

| Border | Where it is |
| --- | --- |
| **Outer** | Around the whole table. |
| **Between columns** | Between one column and the next. |
| **Header / body** | Between the headings and the first row. |
| **Between rows** | Between one row and the next. |

The tutorial styles a table in [Lay out the page](../../../tutorial/5-lay-out-the-page.md).
