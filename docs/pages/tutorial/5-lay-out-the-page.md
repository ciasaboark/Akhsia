# Step 5: Lay out the page

The [Table Layout](../manual/table-layout/index.md) is the place for raw data. It is the right choice when you only need to look at the results, export them
to a CSV or XLSX file, or copy values and paste them into another program. To share a report, you design a printable page
for it. In this step you will start from a ready-made design, add the shop's logo, and style the table. It will be the
second [page set](../manual/page-sets/index.md) of the finished report: the table of sales, as it comes out of the [query](../manual/reports/queries.md).

## Choose a page design

1. Choose **View** > **Page Layout**, or press {{ key:page-layout }}.

    Akhsia offers to **Create a printable page layout**. You can start with a blank page, or with one of the standard
    [templates](../manual/templates/index.md): **US Letter, portrait**, **11 x 17, landscape** and **A4, portrait**.

    ![The Page Layout start screen, with three standard templates](images/13-page-layout-start.png)

2. Select **US Letter, portrait**, and then select **Add Page Set**.

If you prefer A4 paper, choose **A4, portrait** instead. The rest of the tutorial is the same.

## The page set

A **page set** is a design for a kind of page: its size, its margins, and what appears on it. The template has already
filled in the page set, with a title, the date, your table of results, and a page number.

![The Page Layout showing the new page set and its settings](images/14-page-set.png)

On the right you can see the settings of the page set:

- **Name**: what the page set is called in the list.
- **Page Size** and **Orientation**: the size of the paper, and whether it is upright or sideways.
- **Units**: the system of measurement that sizes are shown in.
- **Margins**: the empty space around the edge of the page.

## Look at the page editor

Click **Edit Page Set** at the bottom of the side panel to open the page editor.

![The page editor, showing the page and its list of components](images/15-page-editor.png)

The editor has three parts:

- On the left, **Page Components** lists everything on the page: the page number, the table of query results, a line, the
  current date and the report title.
- In the middle is the page itself, as it will be printed.
- On the right are the settings of whatever you select. Nothing is selected yet, so it reads **No Selection**.

Select any item in the **Page Components** list, or on the page, and its settings appear on the right.

## Add the shop's logo

You will also need the shop's logo.

[:material-download: Download the logo](files/harbor-street-goods-logo.png){ .md-button download="harbor-street-goods-logo.png" }

1. Above the **Page Components** list, select **+** and choose **Image**.
2. In the settings on the right, select **Browse** and choose `harbor-street-goods-logo.png`.
3. Akhsia asks how the image should be stored. Leave **Embed** selected, and select **Next**.

    ![The Image Source window, with Embed selected](images/16-image-source.png)

    !!! tip "Link or embed?"

        **Embed** keeps a copy of the image inside the report. The report carries its logo with it, which makes it easy
        to share, move or archive. Choose it for reports that leave your computer, and for this tutorial.

        **Link** remembers where the file is, and does not copy it. If you replace the image file later, every report
        that links to it shows the new image the next time it is opened. Choose it for something that changes now and
        then, such as a logo that is shared by many reports on the same computer.

4. The next window lets you shrink the embedded copy. Keep the original size and select **Add Image**.

    ![The window for resizing the embedded copy of the image](images/17-image-size.png)

The logo appears on the page, in a box of its own. With the box selected, drag it to the top right corner of the page,
and drag the handles on its edges to make it about two and a half inches wide.

!!! tip "Exact positions"

    To place something precisely, enter numbers in the settings on the right: select a value, type the new one, and
    press Tab. For this logo, use these:

    | Setting | Value |
    | --- | --- |
    | **X (in)** | `5.1` |
    | **Y (in)** | `0.95` |
    | **Width (in)** | `2.4` |
    | **Height (in)** | `0.32` |

The logo now covers the date. Select the date on the page, or **Current Date** in the **Page Components** list, and drag it down to
just below the logo. (Or set its **Y (in)** to `1.35`.) The title stays where it is, on the left.

## Style the table

Everything in the table can be styled, from a single cell to the whole table.

1. In the **Page Components** list, select **Header: month**, the heading of the first column.
2. Under **Colors**, select the **Background color** button. In the color window, choose **Custom** and enter
   a deep blue: **R** `7`, **G** `28` and **B** `53`, which is the blue of the logo. Confirm with the **Select** button.
3. Select the **Font color** button, and choose white in the same way: `255` for all three.
4. Select **Apply Style to Whole Header**, so that the other two headings match.

    ![The settings of a header cell, with a dark blue background and white text](images/18-table-header.png)

Now select **Query Table** to change the table itself. Under **Borders**, switch on **Outer** and **Between columns**.
**Header / body** and **Between rows** are already on. Each of the four borders can be switched on and off separately.

![The border settings of the table](images/19-table-borders.png)

Click an empty part of the editor to clear the selection. The first page is finished.

![The finished page, with the logo, the styled header and the borders](images/20-first-page-logo.png)

To leave the editor, select the **X** next to **Editing 'US Letter, portrait'**.

[Continue to Step 6: Add a chart](6-add-a-chart.md){ .md-button }
