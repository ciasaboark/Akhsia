# Creating a schedule

Choose **Schedule** > **Scheduled Jobs**, and select **New Schedule**. The **New Schedule** window has three tabs: **Report**,
**Schedule** and **Output**. Fill in each, and select **Save Schedule**.

**Save Schedule** stays unavailable until the [schedule](index.md) has a name, a report, and an existing folder to write to. Hold the pointer
over it to see what is missing.

## The Report tab

![The Report tab, with a report chosen and a prompt answered](images/sched-editor-report.png)

| Setting | What it does |
| --- | --- |
| **Schedule Name** | What the schedule is called in lists. It is required. |
| **Report** | Select **Choose Report…** and choose an `.akh` file. Akhsia keeps a **frozen copy** of the report with the schedule. |
| **Set prompt parameters** | Says what each of the report's prompts is answered with. See below. |

### Prompt values

A report that has prompts has nobody to answer them when it runs by itself. Select the gear button beside **Set prompt
parameters** to answer each one in advance.

![The Run Options window, with the answer to a date prompt](images/sched-prompt-parameters.png)

For each prompt you either enter a value, which is used on every run, or switch on **Automatic**, which works the value out again
for each run. **Automatic** is available for date, time and date-time prompts, and uses the prompt's own default, such as
*Yesterday* or *Beginning of Week*. See [Prompts in scheduled reports](../reports/prompts.md#prompts-in-scheduled-reports).

A report with no prompts says **No prompt parameters required**.

## The Schedule tab

![The Schedule tab, with the report set to run every day at 09:00](images/sched-editor-schedule.png)

### Time basis

**Time basis** decides which clock the schedule follows. The information button beside it explains it with an example.

| Time basis | What it does |
| --- | --- |
| **Use my timezone** | Runs at the time that you choose on your computer's clock, including after travel or a change to daylight saving time. A 9 AM schedule runs at 9 AM in New York, and after you move to Chicago, at 9 AM in Chicago. |
| **Use fixed timezone** | Runs at the time that you choose in the timezone that you select, wherever your computer is. 9 AM in America/New_York runs at 8 AM when your computer is in Chicago. |

### Frequency

**Frequency** is how often the schedule runs. The settings under it change with the choice.

| Frequency | What you set |
| --- | --- |
| **Every N minutes** | **Every (minutes)**, from 1 to 1439. The count starts again at midnight. |
| **Hourly** | The **Hours of the day** to run in, with **All** and **None** buttons, and the **Minute** past each hour. |
| **Daily** | The **Days of the week**, and the **Time** of day. |
| **Monthly** | The **Months**, the **Day of month** from 1 to 31, and the **Time** of day. |
| **Custom cron** | A **Cron expression**, for patterns that the others cannot make. |

A time is written as hours and minutes, such as `09:00`, or chosen with the clock button. At least one day, hour or month must be
ticked.

![An hourly schedule](images/sched-editor-hourly.png)

![A monthly schedule](images/sched-editor-monthly.png)

A **cron expression** has five fields: minute, hour, day of the month, month and day of the week. `0 9 * * *` is every day at
09:00.

![A custom cron schedule](images/sched-editor-cron.png)

### Next Scheduled Runs

Under the settings, **Next Scheduled Runs** describes the schedule in words and lists the next few times that it will run, so that
you can check that it does what you meant. It follows the settings as you change them.

### Missed runs

A run is *missed* when it was due while Akhsia was not running. **Missed Runs** says what to do about it when Akhsia starts
again:

| Choice | What it does |
| --- | --- |
| **Skip** | Does nothing. The next run is the next one that is due. This is the default. |
| **Run Last** | Runs only the most recent of the runs that were missed. |
| **Run All** | Queues up to 50 of the most recent missed runs per schedule. Catch-up runs already queued or running count toward that limit. |

With **Run All** and a file output, **Avoid output collisions** appears. When it is on, which it is to begin with, Akhsia only runs
the most recent missed job for each output filename, so that a catch-up does not write over the same file again and again. Switch
it off to run all of them, even if they write to the same file.

## The Output tab

The **Output** tab chooses the file format and the folder. See [What a schedule writes](schedule-output.md).

## Saving

Select **Save Schedule**. If the scheduler has been switched off in the settings, Akhsia asks whether to turn it on, since
nothing runs while it is off. See [Running in the background](running-in-the-background.md).
