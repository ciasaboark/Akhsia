# Managing schedules

The **Scheduled Jobs** window ( **Schedule** > **Scheduled Jobs**) is where you look after your [schedules](index.md) and see what they have done.

## The Schedules tab

![The Schedules tab, with one schedule selected](images/sched-window.png)

The top of the tab lists the schedules, one on each row:

| Column | What it shows |
| --- | --- |
| **Report** | The name of the schedule. |
| **Schedule** | When it runs, in words, such as *At 08:00, on Monday. (my timezone)*. |
| **Next Run** | When it will run next. A schedule that is switched off says **Disabled**. |
| **Last Run Status** | How the last run went, and when. |
| **Enabled** | A switch that turns the schedule on and off. A schedule that is off keeps its settings and runs no more until you switch it on. |

The three dots at the end of a row open the **Schedule actions**:

| Action | What it does |
| --- | --- |
| **Run Now** | Runs the schedule at once, with its own settings, without waiting for its time. |
| **Set Run Options / Edit** | Opens the schedule for changing. |
| **Delete** | Removes the schedule, after you confirm. A deleted schedule cannot be brought back. |

### The details of a schedule

Select a schedule to see its details below the list, with **Run Now** and the same actions:

| Section | What it shows |
| --- | --- |
| **Report** | The report that the schedule runs, and when its frozen copy was **Captured**. |
| **Schedule** | The times in words, and the **Last Run** and **Next Run**. |
| **Job** | Whether it has **Prompt values**, **Set** or **None**, with an information button that shows them. The **Output Type**, and the **Output Path** with a folder button that shows the most recent file, or opens the folder. |
| **History** | The **Number of runs**, and a **View run history** link to the History tab. |

### Changing a schedule

Choose **Set Run Options / Edit** to open the **Edit Schedule** window. It is the same window as for a new schedule, with the three
tabs, filled in. Change what you need and select **Save Schedule**.

To give the schedule a newer version of its report, select **Choose Report…** again on the **Report** tab and choose the file. The
schedule then uses that version from its next run.

If the schedule is changed or deleted while its window is open, Akhsia says so and asks you to open it again.

## The Jobs tab

![The Jobs tab](images/sched-jobs-tab.png)

The **Jobs** tab shows what is happening now and soon:

- **Active Jobs** are running at this moment. Each shows its **Status**, when it was **Enqueued** and when it **Started**, and a
  **Cancel run** button.
- **Upcoming Jobs** are due in the next 24 hours, with the **Scheduled start** of each. The button on a row cancels that one run,
  **without disabling the schedule**.

## The History tab

![The History tab](images/sched-history-tab.png)

**History** keeps a record of every run:

| Column | What it shows |
| --- | --- |
| **Schedule Name** | The schedule that ran. |
| **Status** | A mark for how it ended. Hold the pointer over it for the status in words. |
| **Job End Time** | When it finished. |
| **Results** | What it did, such as *Wrote /tmp/Documents/Monthly_Sales.pdf*, or why it failed. |
| **Actions** | **Run details**, an information button that lists when the run was enqueued, started and completed, how long it took, its status, its output and the path of the file; and **Show in folder**, which shows the file in your file manager. |

Select the magnifying glass to search the history. You can search every field at once, or limit the search to one with `name:`,
`report:`, `status:` or `result:`, such as `status:failed`. Put a phrase in double quotes to search for it as it is written.

When a run fails, its result and its details say why.
