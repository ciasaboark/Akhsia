# The main window

Everything in Akhsia happens in one window. This page describes its parts, and then lists every command in its menus.

![The main window, showing a report in the Table Layout](images/main-window.png)

## The parts of the window

- The **title bar** shows the name of the report that you are working on. An asterisk before the name, as in
  **[\* Monthly Sales]**, means that the report has changes that you have not saved.
- The **menu bar** holds every command. The sections below list them.
- The **toolbar** has buttons for the commands that you use most: creating, opening, saving and closing a report,
  printing, copying, undoing and redoing, showing a report's prompts, and refreshing its data. Hold the pointer over a
  button to see its name.
- The **workspace** is the large area in the middle, where the report is shown in one of two layouts.
- The **status bar** along the bottom shows the connection that the report uses, and when its data was last read.

### The two layouts

A report is shown in one of two layouts. Choose between them in the **View** menu.

| Layout | Shortcut | What it is for |
| --- | --- | --- |
| **Table Layout** | {{ key:table-layout }} | Looking at the data, and working with it |
| **Page Layout** | {{ key:page-layout }} | Designing the printable pages of the report |

The Table Layout is the right choice when you only need to look at the results, export them to a CSV or XLSX file, or copy
values and paste them into another program. A report that has more than one query shows a tab for each query at the
bottom of the Table Layout.

### The status bar

On the left, the status bar names the connection that the report uses, with an icon that shows whether it is connected.
Next to the name are three buttons: **Connect**, **Disconnect** and **Edit Connection**. On the right it shows when the
query last ran and how many rows it returned. Hold the pointer over the connection's name to see its description.

## Working with several reports

You can have more than one report open. The **Window** menu lists them, with a dot beside the one that you are working on,
and choosing one brings it forward. To move to the next report from the keyboard, press {{ key:next-report }}.

## The menus

Some items are dimmed when they do not apply, such as **Copy** when nothing is selected. A few items appear only in one
layout.

### File

![The File menu](images/menu-file.png)

| Item | What it does |
| --- | --- |
| **New** ({{ key:new }}) | Creates a report. See [Creating a report](../reports/creating-a-report.md). |
| **Open** ({{ key:open }}) | Opens a saved report. |
| **Import** | Creates a report from a Cognos file. See [Importing Cognos reports](../reports/importing-cognos.md). |
| **Close** ({{ key:close }}) | Closes the report. Akhsia asks first if it has unsaved changes. |
| **Save** ({{ key:save }}) | Saves the report. |
| **Save As** ({{ key:save-as }}) | Saves the report under another name or in another place. |
| **Export** ({{ key:export }}) | Writes the report to a PDF, Excel or CSV file. |
| **Print** ({{ key:print }}) | Prints the pages of the report. It is available in the Page Layout. |
| **Exit** | Closes Akhsia. |

### Edit

![The Edit menu](images/menu-edit.png)

| Item | What it does |
| --- | --- |
| **Copy** ({{ key:copy }}) | Copies the selected values. |
| **Copy As** | Copies the selection in another form: **Raw Values**, exactly as the database returned them, or **With Formatting** ({{ key:copy-with-formatting }}). |
| **Preferences** ({{ key:preferences }}) | Opens the settings of Akhsia. |

### View

![The View menu](images/menu-view.png)

| Item | What it does |
| --- | --- |
| **Table Layout** ({{ key:table-layout }}) | Shows the data as a table. |
| **Page Layout** ({{ key:page-layout }}) | Shows the printable pages. |
| **Show Minimap** | Shows a small overview of a long table beside it. |
| **Freeze Headers** | Keeps the column headings in view as you scroll. It is on by default. |
| **Show Row Numbers** | Numbers the rows of the table. |

### Report

![The Report menu](images/menu-report.png)

| Item | What it does |
| --- | --- |
| **Close** ({{ key:close }}) | Closes the report. |
| **Edit Report** ({{ key:edit-report }}) | Opens the report's title, queries and prompts for editing. |
| **Manage Prompts** | Opens the report's prompts, so that you can change them. |
| **Show Prompt** ({{ key:show-prompt }}) | Asks for the report's prompts again, and runs the report with the new answers. |
| **Refresh** ({{ key:refresh }}) | Runs the queries again, so that the data is up to date. |
| **Manage Templates** | Opens your templates. |

### Connection

![The Connection menu](images/menu-connection.png)

| Item | What it does |
| --- | --- |
| **Manage Connections** | Opens the list of connections. See [Connections](../connections/index.md). |
| **Connect** | Connects to the database that the report uses. |
| **Disconnect** | Closes that connection. |
| **Connection Info** | Shows the details of the report's connection. |

### Schedule

![The Schedule menu](images/menu-schedule.png)

| Item | What it does |
| --- | --- |
| **Scheduled Jobs** | Opens the window where reports are scheduled to run by themselves. |

### Window

Lists the open reports, as described above.

![The Window menu, listing one open report](images/menu-window.png)

### Help

![The Help menu](images/menu-help.png)

| Item | What it does |
| --- | --- |
| **Manual** | Opens this manual. |
| **About Akhsia** ({{ key:about }}) | Shows the version of Akhsia. |
