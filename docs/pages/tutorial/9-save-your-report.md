# Step 9: Save your report

Saving keeps the report, including its [query](../manual/reports/queries.md), its [connection](../manual/connections/index.md) and its page design, so that you can open it again later.

## Save the report

1. Choose **File** > **Save**, or press {{ key:save }}.
2. In the **Save Report As** window, the **Name** is filled in from the report's title: `Monthly Sales.akh`. Choose a
   folder, and select **Save**.

Akhsia reports are saved with the `.akh` extension.

The asterisk in the title bar disappears. The report is now saved.

## Open it again

To open a saved report, choose **File** > **Open**, or press {{ key:open }}, and choose the `.akh` file. You can also
choose **Open Report** on the start page. Akhsia opens the report and runs its query again, asking for the date once more, so the results are up to date.

!!! note "Sharing a report"

    You can send a saved report to someone else. A report remembers the *name* of its connection, not the database
    itself, so the other person needs a connection with the same name, here **Sample Shop**, that points to their own
    copy of the data.

    If they do not have one, Akhsia warns them when they open the report and asks whether to continue loading it. They
    can load it anyway, and then point the report at a connection of their own: in **Report** > **Edit Report**, select
    each query on the **Query** tab and choose another connection from its **Connection** list.

## What next?

You now have a PDF of the sales data, and a saved report that can make it again. If the numbers are needed regularly, say
every Monday, you could open the report each week, answer the date [prompt](../manual/reports/prompts.md) and export a fresh PDF.

A better way is to let Akhsia do that work. You can [schedule](../manual/scheduling/index.md) the report to run automatically, and have the PDF waiting
for you each time.

[Continue to Step 10: Run the report on a schedule](10-run-on-a-schedule.md){ .md-button }
