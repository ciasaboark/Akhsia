# The main window

Everything in Akhsia happens in one window. This page describes its parts. [The menus](menus.md) lists every command.

When you start Akhsia, with no report open, the window shows the **start page**. It has three cards: **Add Connection**, to tell Akhsia
where your data is, **Create Report**, and **Open Report**. Once a report is open, the start page is replaced by the report.

![The start page](images/start-page.png)

A report that is open looks like this:

![The main window, showing a report in the Table Layout](images/main-window.png)

## The parts of the window

- The **title bar** shows the name of the report that you are working on. An asterisk before the name, as in
  **[\* Monthly Sales]**, means that the report has changes that you have not saved.
- The **menu bar** holds every command. See [The menus](menus.md).
- The **toolbar** has buttons for the commands that you use most: creating, opening, saving and closing a report,
  printing, copying, undoing and redoing, showing a report's [prompts](../reports/prompts.md), and refreshing its data. Hold the pointer over a
  button to see its name.
- The **workspace** is the large area in the middle, where the report is shown in one of two layouts.
- The **status bar** along the bottom shows the connection that the report uses, and when its data was last read.

### The two layouts

A report is shown in one of two layouts. Choose between them in the **View** menu.

| Layout | Shortcut | What it is for |
| --- | --- | --- |
| **Table Layout** | {{ key:table-layout }} | Looking at the data, and working with it |
| **Page Layout** | {{ key:page-layout }} | Designing the printable pages of the report |

The [Table Layout](../table-layout/index.md) is the right choice when you only need to look at the results, export them to a CSV or XLSX file, or copy
values and paste them into another program. A report that has more than one [query](../reports/queries.md) shows a tab for each query at the
bottom of the Table Layout.

### The status bar

On the left, the status bar names the connection that the report uses, with an icon that shows whether it is connected.
Next to the name are three buttons: **Connect**, **Disconnect** and **Edit Connection**. On the right it shows when the
query last ran and how many rows it returned. Hold the pointer over the connection's name to see its description.

## Working with several reports

You can have more than one report open. The **Window** menu lists them, with a dot beside the one that you are working on,
and choosing one brings it forward. To move to the next report from the keyboard, press {{ key:next-report }}.

## The menus

Every command is in the menus along the top of the window. [The menus](menus.md) lists them all, with their shortcuts.
