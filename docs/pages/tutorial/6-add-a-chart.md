# Step 6: Add a chart

The first page shows the numbers, but a [chart](../manual/page-set-editor/widgets/charts/index.md) shows the shape of the year at a glance: which months were strong, and which
were quiet. In this step you will add a second [page set](../manual/page-sets/index.md) with a chart on it, and move it to the front.

## Add a page set from a blank page

1. In the Page Layout, select **Add Page Set**.
2. This time, select **Start with a blank page →**.
3. Set the page size to **Letter**, leave the orientation as **Portrait**, and select **Add Page Set**.

    ![The New Page Set dialog, with a blank Letter page](images/21-new-page-set.png)

The new page set is called **Page Set 2**. It starts out empty, so you decide exactly what goes on it.

## Add the chart

1. From the page set list, click **Page Set 2** to select it, then click **Edit Page Set** at the bottom of the side
   panel.
2. Above the **Page Components** list, select **+** and choose **Chart**.

    A chart appears on the page. On the right, the **Chart type** is a list of kinds of chart, such as line, bar, pie and
    area charts.

3. Open the list and choose **Bar Chart**.

    ![The chart type list in the page editor](images/22-chart-type.png)

A chart needs data. Under **Series**, select **+ Add**. The **Add Bar Series** window opens.

1. On the **Series** tab, enter `Sales` as the **Name**, and choose **Query 1** as the **Query**.
2. Select the **Data** tab. It lists the columns of the [query](../manual/reports/queries.md) on the left: `month`, `orders` and `sales`.
3. Set the **X axis**, the labels along the bottom, to `month`.
4. Set the **Y axis**, the numbers that are drawn, to `sales`.

    ![The Data tab of Add Bar Series, with month on the X axis and sales on the Y axis](images/23-add-series.png)

5. Select **Add Series**.

The chart now shows one bar for each month that the query returned.

## Make room for it

A new chart is small. Drag a corner handle to make it wider and taller, so that it fills the width of the page.

Then add a title and a note:

1. Select **+** and choose **Report Title**. It is placed at the top of the page.
2. Select **+** and choose **Text**. In the **Text** box on the right, enter a sentence, such as
   `Sales for each month since the start of the fiscal year.`, and drag the text below the chart.

![The finished chart page in the page editor](images/24-chart-page.png)

Finally, add the logo again, larger this time, at the top and in the middle of the page:

1. Select **+** and choose **Image**, and then choose `harbor-street-goods-logo.png` and **Embed** it, as you did in the
   last step.

    !!! tip "One copy, however many times"

        Akhsia recognizes an image that is already embedded in the report, and uses the same copy again. The logo is
        stored once in the report, even though it now appears on two pages, so the file does not grow.

2. Drag it to the top of the page and make it about four inches wide. To place it exactly in the middle, set its
   **X (in)** to `2.25`, **Y (in)** to `0.55`, **Width (in)** to `4` and **Height (in)** to `0.52`. The page is 8.5 inches
   wide, so a logo that is 4 inches wide, starting at 2.25 inches, is exactly in the middle.

![The chart page, with the logo at the top](images/25-chart-page-logo.png)

When you are happy with the page, select the **X** next to **Editing 'Page Set 2'** to leave the editor.

## Move it to the front

Page sets are printed in the order that they are listed. To put the chart first, drag **Page Set 2** to the left of the
other page set.

![The two page sets, with the chart page first](images/26-page-set-order.png)

[Continue to Step 7: Spread a table over several pages](7-more-than-one-page.md){ .md-button }
