# Step 3: View the results

When the report opens, Akhsia runs the [query](../manual/reports/queries.md) and shows the answer as a table.

![The Monthly Sales report in Table Layout, with twelve rows](images/07-table-layout.png)

The table has one row for each month, with the columns that the query asked for: `month`, `orders` and `sales`.

At the bottom of the window, the status bar shows which [connection](../manual/connections/index.md) the report uses, when the query last ran, and how
many rows it returned. For this report that is **12 rows**.

Look at the first two rows. January and February are in the table, but Harbor Street Goods starts its fiscal year in March, so
those months belong to the year before. In the next step you will make the report ask which date to start from.

## Table Layout and Page Layout

Akhsia shows a report in one of two layouts. You can switch between them in the **View** menu.

| Layout | Shortcut | Purpose |
| --- | --- | --- |
| **Table Layout** | {{ key:table-layout }} | A table of the results, for looking at and working with the data |
| **Page Layout** | {{ key:page-layout }} | Printable pages that you design, for sharing the results |

You are looking at the [Table Layout](../manual/table-layout/index.md). Later you will use the [Page Layout](../manual/page-sets/index.md#page-layout-and-table-layout) to prepare the report for printing.

## Refresh the data

The results show the data as it was when the query ran. To run the query again, choose **Report** > **Refresh**, or press
{{ key:refresh }}.

!!! note "The mark in the title bar"

    An asterisk before the report's name in the title bar, as in **[\* Monthly Sales]**, means that the report has changes
    that you have not saved. You will save it in [Step 9](9-save-your-report.md).

[Continue to Step 4: Add a prompt](4-add-a-prompt.md){ .md-button }
