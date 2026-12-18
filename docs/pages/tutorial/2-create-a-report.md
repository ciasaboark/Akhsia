# Step 2: Create a report

A report begins with a **query**, which is a question that you ask the database. The answer becomes the content of the
report. In this step you will ask for the shop's sales, one row for each month.

## Start a new report

On the start page, select **Create Report**. You can also choose **File** > **New**, or press {{ key:new }}.

The **New Report** dialog has three tabs: **Info**, **Query** and **Prompts**.

## Describe the report

On the **Info** tab, fill in:

- **Title**: `Monthly Sales`. The title appears on the report and in the window.
- **Author**: `Harbor Street Goods`. This is optional.
- **Description**: `Sales for each month, without the cancelled orders.` This is optional.

![The Info tab of the New Report dialog](images/05-report-info.png)

The title, author and description are also stored in the PDF that you will create in [Step 8](8-export-to-pdf.md).

## Write the query

1. Select the **Query** tab.
2. Next to **Connection**, choose **Sample Shop**. Akhsia sets the **SQL Variant** to **SQLite** to match.
3. Click in the editor and enter this [query](../manual/reports/queries.md). To save typing, use the copy button at the top right of the box and paste it
   in.

    ```sql
    SELECT strftime('%Y-%m', o.ordered_on) AS month,
    COUNT(DISTINCT o.id) AS orders,
    ROUND(SUM(i.quantity * p.unit_price), 2) AS sales
    FROM orders o
    JOIN order_items i ON i.order_id = o.id
    JOIN products p ON p.id = i.product_id
    WHERE o.status <> 'cancelled'
    GROUP BY month
    ORDER BY month
    ```

This query asks the database for one row for each month. Each row shows the month, the number of orders, and the total
value of the items sold. It leaves out the orders that were cancelled.

Akhsia checks the query as you type. The message at the bottom of the editor, **SQLite SQL is valid**, tells you that it
can run it.

![The Query tab, showing the Sample Shop connection and the query](images/06-report-query.png)

!!! note "Safe Mode"

    **Safe Mode** is switched on by default. It keeps reports to reading data: Akhsia rejects any query that would change
    what is stored in the database.

!!! note "The Prompts tab"

    A [prompt](../manual/reports/prompts.md) lets a report ask for a value, such as a date, each time it runs. You will leave it empty for now and add a prompt in [Step 4](4-add-a-prompt.md).

## Create the report

Select **Create Report**. Akhsia opens the report and runs the query straight away.

[Continue to Step 3: View the results](3-view-the-results.md){ .md-button }
