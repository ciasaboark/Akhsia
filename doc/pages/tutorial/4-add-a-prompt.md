# Step 4: Add a prompt

Look again at the table of results. It begins with January and February, but Harbor Street Goods starts its fiscal year
in March. Those two months belong to the previous year, and they should not be in this report.

You could change the [query](../manual/reports/queries.md) every time the dates change. A better way is to let the report **ask** for the date. A request for a
value that a report makes each time it runs is called a **prompt**.

## Open the report for editing

1. Choose **Report** > **Edit Report**, or press {{ key:edit-report }}.

    The **Edit Report** dialog opens with the same three tabs you used to create the report: **Info**, **Query** and
    **Prompts**.

2. Select the **Prompts** tab. The report has no prompts yet.

## Create the prompt

1. Select **+** to add a prompt.
2. Fill in the **New Prompt** dialog:

    | Field | Value |
    | --- | --- |
    | **Variable Name** | `start_date` |
    | **Data Type** | Date |
    | **Display Message** | Show sales from this date |
    | **Default Date Type** | Type In |
    | **Default Value** | `2025-03-01` |

    ![The New Prompt dialog, filled in](images/09-new-prompt.png)

    The **Variable Name** is how the query refers to the answer. The **Display Message** is the text that people see when the
    prompt appears. The default value is what the prompt starts with, so most of the time the person running the report
    only has to confirm it.

3. Select **Create Prompt**.

    The prompt appears in the list, with its details on the right.

    ![The Prompts tab, listing the new prompt](images/08-prompts-tab.png)

## Use the prompt in the query

1. Select the **Query** tab.
2. In the query, change the `WHERE` line so that it reads:

    ```sql
    WHERE o.status <> 'cancelled' AND o.ordered_on >= ??start_date??
    ```

    You can type `??start_date??` yourself, or place the cursor and select **Insert Prompt** and then **start_date**.
    Akhsia replaces the marker with the answer each time the report runs.

    ![The Query tab, with the prompt in the WHERE line](images/10-prompt-in-query.png)

3. Select **Apply Changes**.

Akhsia shows the prompt straight away.

![The Report Prompts dialog, asking for a date](images/11-report-prompts.png)

Leave the date as `2025-03-01` and select **Run Report**. The table now has **10 rows**, from March to December.

![The table of results, starting in March](images/12-filtered-table.png)

To see the prompt again, choose **Report** > **Show Prompt**, or press {{ key:show-prompt }}. Enter another date, and
the table follows.

[Continue to Step 5: Lay out the page](5-lay-out-the-page.md){ .md-button }
