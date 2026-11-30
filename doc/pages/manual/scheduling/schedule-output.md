# What a schedule writes

The **Output** tab of the [schedule window](creating-a-schedule.md) says what the schedule writes, and where.

![The Output tab, writing an Excel workbook](images/sched-editor-output.png)

**Output Type** is **File**: a schedule writes the result to a file. Choose the format, and where the file goes.

## Export format

| Setting | What it does |
| --- | --- |
| **File Format** | **Excel Workbook**, **CSV** or **PDF**. |
| **Export raw values** | Writes values exactly as the database returned them, instead of using the formats that Akhsia applies. |

An Excel workbook has a worksheet for each [query](../reports/queries.md) of the report.

**CSV** writes the rows of one query, so it asks which:

![The Output tab, writing a CSV file](images/sched-editor-output-csv.png)

| Setting | What it does |
| --- | --- |
| **CSV Query** | The query whose rows are written. |
| **CSV Separator** | What goes between values: **Comma**, **Tab**, **Semicolon** or **Pipe**. |
| **Include CSV column headers** | Writes the column names as the first row. |

**PDF** writes the report's pages, so it asks which [page sets](../page-sets/index.md) to include. A report with no page layout cannot be written as a PDF.

![The Output tab, writing a PDF](images/sched-editor-output-pdf.png)

Select the gear button beside **Page sets** to choose them. They are all included to begin with.

![The PDF Page Sets window](images/sched-pdf-page-sets.png)

## Export path

| Setting | What it does |
| --- | --- |
| **Export Folder** | The folder that the files are written to. It must exist, and it is required. Select the folder button to browse for it. |
| **Filename Template** | The name of the file. It can include the date and time of the run. See below. |
| **Existing File** | What to do when the file is already there: **Add a numbered suffix** (the default), **Skip**, or **Overwrite**. |

## Filename templates

A filename [template](../templates/index.md) is a name with placeholders in it, which are replaced for each run. Select the information button beside it for the list.

![The filename template help](images/sched-filename-help.png)

| Placeholder | Is replaced with |
| --- | --- |
| `${year}`, `${month}`, `${day}` | The parts of the date of the run |
| `${hour}`, `${minute}`, `${second}` | The parts of the time of the run |
| `${date}` | The date of the run |
| `${time}` | The time of the run |
| `${schema}` | The selected [schema](../connections/schemas.md) |

For example, `sales-${date}.pdf` makes a new file each day. Enter only a filename: the folder is chosen separately, and a path is not
allowed.

