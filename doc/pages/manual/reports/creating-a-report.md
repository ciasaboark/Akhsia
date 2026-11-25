# Creating a report

Choose **File** > **New**, or press {{ key:new }}. You can also select **Create Report** on the start page. The **New Report**
window opens, with three tabs: **Info**, **Query** and **Prompts**.

## Info

| Field | What to enter |
| --- | --- |
| **Title** | The name of the report. It is shown in the title bar, and it is the default name of the file. |
| **Author** | The person or team that owns the report. Optional. |
| **Description** | What the report shows. Optional. |

![The Info tab of the New Report window](images/new-report-info.png)

The title, author and description are also stored in a PDF that you export from the report, as its document properties.

## Query

The **Query** tab is where you write the SQL that fetches the data. See [Queries](queries.md) for everything that you can do
here. A report needs at least one query, and each query needs a connection.

![The Query tab of the New Report window, with a query written](images/new-report-query.png)

## Prompts

The **Prompts** tab lists the prompts that the report shows each time it runs. A new report has none. The tutorial shows how
to [add a prompt](../../tutorial/4-add-a-prompt.md).

![The Prompts tab of the New Report window, with no prompts yet](images/new-report-prompts.png)

## Safe Mode

**Safe Mode** is a check box at the top of the window. It is switched on by default. In Safe Mode, Akhsia rejects any query
that would change what is stored in the database, so a report can only read data.

## Create the report

Select **Create Report**. Akhsia checks the report, opens it and runs its queries straight away. If something is wrong, such
as an error in the SQL, a message beside the editor says what.

## Edit a report later

Choose **Report** > **Edit Report**, or press {{ key:edit-report }}. The same window opens, with the report's current
information, queries and prompts, and a button, **Apply Changes**, where **Create Report** was. When you apply the changes,
Akhsia runs the report again.
