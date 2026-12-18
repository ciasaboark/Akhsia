# Step 10: Run the report on a schedule

A report that is useful once is usually useful again. Instead of opening it every Monday, you can have Akhsia run it and
save the PDF for you.

!!! note "Akhsia must be running"

    Scheduled reports run only while Akhsia is open. If it is not running at the time, the run is skipped or, if you
    choose, made up when Akhsia next starts.

## Create the schedule

1. Choose **Schedule** > **Scheduled Jobs**, and select **New Schedule**.
2. On the **Report** tab, enter a **Schedule Name**, such as `Monthly sales PDF`.
3. Select **Choose Report…** and choose the `Monthly Sales.akh` file that you saved in the last step.

    ![The Report tab, with the report chosen and its prompt answered](images/33-schedule-report.png)

    !!! note "The schedule keeps a frozen copy"

        Akhsia keeps a frozen copy of the report with the [schedule](../manual/scheduling/index.md), so changing the original later does not change what
        the schedule produces.

        If you do improve the report, reopen the schedule: select it in the **Scheduled Jobs** window, select the menu
        button at the end of its row, and choose **Set Run Options / Edit**. On the **Report** tab, select **Choose
        Report…** again and choose the new version of the report. From then on, the schedule uses that version.

4. Under **Set prompt parameters**, select the gear button. Nobody will be there to answer the date [prompt](../manual/reports/prompts.md) when the report
   runs, so you answer it now: the date `2025-03-01` is used on every run. If you would rather have the date worked out on
   each run, tick **Automatic**. Select **Done**.

    ![The prompt value for a scheduled report](images/34-schedule-prompt.png)

## Choose when it runs

Select the **Schedule** tab.

- **Time basis** decides whether the time follows your time zone or stays fixed to one.
- **Frequency** is how often the report runs. With **Daily**, you pick the days of the week.
- **Time** is the time of day.
- **Missed Runs** decides what happens if Akhsia was closed at the time.

Untick every day except **Mon**, and set the time to `08:00`. **Next Scheduled Runs** shows the next few dates, so that
you can check the result.

![The Schedule tab, set to every Monday at 08:00](images/35-schedule-when.png)

## Choose what it produces

Select the **Output** tab.

1. Set the **File Format** to **PDF**. **Page sets** lets you include only some of them.
2. Choose an **Export Folder**.
3. The **Filename Template** is the name of the file. **Existing File** decides what happens when the file is already
   there: by default, Akhsia adds a number to the new file's name.

![The Output tab, set to produce a PDF](images/36-schedule-output.png)

Select **Save Schedule**. If the scheduler is switched off, Akhsia asks whether to turn it on. Select **Enable Scheduler**.

## Check that it works

You do not have to wait until Monday. In the **Scheduled Jobs** window, select the schedule and then **Run Now**. When
the run has finished, **Last Run Status** shows **Success**, and the PDF is in your export folder.

![The Scheduled Jobs window, after a successful run](images/37-scheduled-jobs.png)

The **Jobs** tab lists runs that are in progress, and **History** keeps a record of the earlier ones.

[Continue to Step 11: Keep a page design as a template](11-save-a-template.md){ .md-button }
