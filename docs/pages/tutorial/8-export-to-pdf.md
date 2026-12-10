# Step 8: Export to PDF

There are two ways to get your [page sets](../manual/page-sets/index.md) onto paper or to someone else.

- **Print** sends them straight from Akhsia to a printer. While the Page Layout is showing, choose **File** > **Print**,
  or press {{ key:print }}, and choose a printer in the print window.
- **Export** writes them to a file. A PDF is the usual choice when you want to send the report to someone, keep a copy,
  or print it later.

In this tutorial you will export a PDF.

## Export the report

1. Choose **File** > **Export**, or press {{ key:export }}.

    The **Export Options** dialog opens. It offers three formats: **CSV**, **XLSX** and **PDF**.

2. Select **PDF**.

    ![The Export Options dialog, with PDF selected](images/31-export.png)

3. By default, the PDF includes every page of every page set, in the order that the page sets are listed. The dialog
   counts them for you: **4 pages selected (6 sheets)**.

    - To leave a page set out, clear the check box next to its name.
    - To include only some of its pages, enter a page range in the box under its name, such as `1` or `1, 3, 5-10`.
      A page range counts pages, not sheets, so choosing page 2 of Page Set 3 prints both of its sheets, **2A** and **2B**.

    For this tutorial, leave everything as it is.

4. Check the **File name**, which starts as the report's title, and use **Browse** to choose the folder in **Save to**.
5. If **Reveal** is switched on, Akhsia shows the file in your file manager when it has finished.
6. Select **Export**.

For a longer report, a progress window shows how far the export has got, and you can cancel it. A short report is finished almost at once.

## The finished PDF

The PDF has the pages that you designed, in the order that the page sets are listed. First comes the [chart](../manual/page-set-editor/widgets/charts/index.md) page, with the
shop's logo in the middle. Then comes the table of sales, with its logo, its date and its page number. The shipments come last.
Their four sheets are in reading order: across the first page, and then across the second.

![The six pages of the exported PDF](images/32-pdf-result.png)

The title, author and description that you entered in [Step 2](2-create-a-report.md) are stored in the PDF as its
document properties. Most PDF viewers show them in a **Properties** or **Document information** window.

## Other formats

The other two formats are for working with the data, not for printing:

- **CSV** writes the rows of a single [query](../manual/reports/queries.md), for use in other programs. A report with several queries shows a tab for
  each one at the bottom of the [Table Layout](../manual/table-layout/index.md), such as **Query 1** and **Query 2**. Akhsia exports the query whose tab is
  selected, so choose the tab you want before you choose **File** > **Export**.
- **XLSX** writes an Excel workbook with one worksheet for each query in the report.

[Continue to Step 9: Save your report](9-save-your-report.md){ .md-button }
