# Exporting and printing

When a report is finished you can **export** it to a file, or **print** its pages. This section describes both.

| To do this | Use |
| --- | --- |
| Send the report to someone, or keep a copy of its pages | Export a **PDF** |
| Work with the data in a spreadsheet | Export an **XLSX** workbook |
| Use the rows in another program | Export a **CSV** file |
| Put the pages on paper now | [Print](printing.md) |
| Produce a file automatically, every week | [Schedule](../scheduling/index.md) the report |

## Exporting

Choose **File** > **Export**, or press {{ key:export }}. The **Export Options** window opens, with a tab for each format. Choose
one, set its options, check the **File name** and the folder under **Save to**, and select **Export**.

- **File name** starts as the report's title, with the extension of the format. Changing the format changes the extension.
- **Save to** is the folder. Select **Browse…** to choose it. Akhsia remembers the folder and the format that you used last.
- **Reveal**, at the top right, shows the file in your file manager when it has been written.
- If a file with that name is already in the folder, the window says **This file already exists.** When you export, Akhsia asks **Replace existing file?**

A longer export shows a progress window, which you can cancel. Akhsia remembers the options of each format.

## Exporting a PDF

![The PDF tab](images/export-pdf.png)

A PDF holds the report's printable pages, as the Page Layout shows them. The window lists the report's [page sets](../page-sets/index.md):

- Clear the check box of a page set to leave it out.
- Under a page set's name, enter the pages to include, such as `1` or `1, 3, 5-10`. Leave it empty for all of its pages.
- The line at the bottom counts what will be written, such as **4 pages selected (6 sheets)**. A page number prints every
  sheet in its row, such as 3A and 3B. See [Page Number](../page-set-editor/widgets/page-number.md).

The title, author and description of the report are stored in the PDF as its document properties.

If the report has [widgets](../page-set-editor/widgets/index.md) that this version of Akhsia cannot draw, it asks **Continue without these widgets in the output?**
first. The widgets are left out of the PDF, and stay in the report.

A report that has no page sets, or whose data has not been fetched, cannot be exported as a PDF. Akhsia says **No pages to
output**.

## Exporting an XLSX workbook

![The XLSX tab](images/export-xlsx.png)

An XLSX file is an Excel workbook with a worksheet for each [query](../reports/queries.md) of the report.

| Option | What it does |
| --- | --- |
| **Auto-Fit Columns** | Sizes each column to fit its longest text. |
| **Apply Basic Formatting** | Applies number formats and cell styles where they fit. |
| **Include Data Types** | Keeps numbers and dates as numbers and dates, where it can. |
| **Export Raw Values** | Writes the data exactly as the database returned it, ignoring the formats of Akhsia. |

## Exporting a CSV file

![The CSV tab](images/export-csv.png)

A CSV file holds the rows of **one query**: the one whose tab is selected at the bottom of the [Table Layout](../table-layout/index.md). Choose the tab
before you open the export window.

| Option | What it does |
| --- | --- |
| **Delimiter** | What separates the values: **Comma**, **Tab**, **Pipe** or **Custom**, for which you enter your own. |
| **Include Headers** | Writes the column names as the first row. |
| **Quote Style** | When values are put in quotes. **When Required** quotes only those that need it; the list also offers **Always**, **Never** and **Non-Numeric**. |
| **Encoding** | **UTF-8**, **UTF-16** or **ASCII**. |
| **Include Byte Order Marker** | Adds a marker at the start of the file, which helps Excel to recognize its encoding. |
| **Export Raw Values** | Writes the data exactly as returned, ignoring the formats of Akhsia. |

## Formats of values

Unless you choose **Export Raw Values**, numbers, dates and times are written with the formats from the **Formats** settings.

## Exporting by schedule

A [schedule](../scheduling/creating-a-schedule.md#the-output-tab) writes the same three formats by itself.
