# Scheduling

A **schedule** makes Akhsia run a report by itself, at the times that you choose, and save the result as a file. Use one for a
report that people need regularly: sales every Monday morning, a stock list at the end of each month. Nobody has to open the
report, answer its prompts and export it.

The [tutorial](../../tutorial/10-run-on-a-schedule.md) shows a schedule being made step by step. This section describes all of
its options.

## How scheduling works

- A schedule has a **report**, **times** at which to run it, and an **output**: the file to write, and where.
- When you create a schedule, Akhsia keeps a **frozen copy** of the report. The schedule runs that copy, so changing the original
  report later does not change what the schedule produces. To use a newer version, edit the schedule and choose the report again.
- Each time that a schedule is due, it makes a **job**. A job runs the queries, writes the file, and is recorded in the history.
- A job has nobody to answer its prompts, so each prompt of the report is given its answer in the schedule.
- Scheduled reports only read data. Their queries are always checked, and one that could change the database is not run.

!!! warning "Akhsia has to be running"

    Schedules run inside Akhsia. When Akhsia is not running, nothing runs. A run that was missed can be skipped or made up when
    Akhsia starts again; see [Missed runs](creating-a-schedule.md#missed-runs). To keep Akhsia available without leaving its
    window open, see [Running in the background](running-in-the-background.md).

## The Scheduled Jobs window

Choose **Schedule** > **Scheduled Jobs** to open the window where schedules are made and watched. It has three tabs.

![The Scheduled Jobs window](images/sched-window.png)

| Tab | What it shows |
| --- | --- |
| **Schedules** | Every schedule, with when it runs next and how its last run went. This is where you make, change, run and delete them. |
| **Jobs** | What is running now, and what is due in the next 24 hours. |
| **History** | A record of every run, with what it wrote. |

## In this section

- [Creating a schedule](creating-a-schedule.md): the report and the times.
- [What a schedule writes](schedule-output.md): the file format, the folder and the file name.
- [Managing schedules](managing-schedules.md): running one now, changing it, and reading the jobs and the history.
- [Running in the background](running-in-the-background.md): the scheduler's settings, notifications, and the system tray.
