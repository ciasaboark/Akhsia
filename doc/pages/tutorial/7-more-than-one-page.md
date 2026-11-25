# Step 7: Spread a table over several pages

The sales table fits comfortably on one page, but not every table does. When a table has more rows than fit on a page,
Akhsia continues it on the next page. When it has more columns than fit across, Akhsia continues it on a sheet beside
the first one. In this step you will see both, with a second query that returns the shop's shipments.

## Add a second query

The sample database has a table of shipments: one row for each parcel that the shop sent, with 15 columns of details such
as the carrier, the weight and the cost. A report can have more than one query. Each table or chart on a page chooses the
query that it shows, so a single page set can draw on several of them.

1. Choose **Report** > **Edit Report**, or press {{ key:edit-report }}, and select the **Query** tab.
2. Above the list of queries, select **+**. A second query, **Query 2**, is added.
3. Enter this query:

    ```sql
    SELECT * FROM shipments ORDER BY id
    ```

    The `*` asks for every column of the table.

    ![Query 2, which returns every shipment](images/27-new-query.png)

4. Select **Apply Changes**. The report asks for its date again, because the prompt belongs to the whole report. Only
   the first query uses the answer. Select **Run Report**.

## Add a page set for the shipments

1. In the Page Layout, select **Add Page Set**, and then **Start with a blank page →**.
2. Set the page size to **Letter**, leave the orientation as **Portrait**, and select **Add Page Set**. The new page set
   is called **Page Set 3**.
3. Select **Page Set 3**, and then **Edit Page Set**.
4. Above the **Page Components** list, select **+** and choose **Query Table**.
5. In the settings on the right, open the **Query** list and choose **Query 2**.

The table fills with shipments. Look at the right edge of the editor: the edge of a second page has appeared beside the
first. You will see why in a moment.

Now make the table fill its page. Drag its handles, or enter these values in the settings on the right:

| Setting | Value |
| --- | --- |
| **X (in)** | `0.5` |
| **Y (in)** | `0.5` |
| **Width (in)** | `7.5` |
| **Height (in)** | `9.5` |

Then select **+** and choose **Page Number**. It is placed under the table, in the middle of the page.

![The shipments table, filling its page, with the next page beginning on the right](images/28-shipments-editor.png)

The second page is there because this page set has a Query Table that is too wide for one page. The first page has room
for ten of the table's 15 columns, so Akhsia continues the other five on a sheet beside it. The editor shows the sheets
next to each other, so that you can see the whole table.

!!! tip "Zooming and panning in the editor"

    Only part of the second sheet fits in the window. To see more of the page set in the editor, turn the mouse wheel to
    zoom in and out, and drag with the right mouse button to move the page around.

    The page viewer, which you will see next, works differently. There the mouse wheel scrolls through the pages, and
    the zoom buttons above them change the size.

## Pages and sheets

Select the **X** next to **Editing 'Page Set 3'** to leave the editor. The page set now shows its pages as a grid.

![Page Set 3 in the Page Layout, with its first two sheets in view](images/29-shipments-pages.png)

The table is **2 pages** tall: 36 of the 50 shipments fit on the first page, and the other 14 continue on the second.
It is also two sheets wide, because the 15 columns do not fit across one sheet. Akhsia names each sheet by its page and
a letter, so the four sheets are **1A**, **1B**, **2A** and **2B**. The status bar under the page shows where you are,
such as **Page 1A, sheet 1 of 4**.

The small preview at the right edge shows all four sheets. Select one to go to it.

Back in the list of page sets, the report now has three.

![The three page sets of the report](images/30-three-page-sets.png)

[Continue to Step 8: Export to PDF](8-export-to-pdf.md){ .md-button }
