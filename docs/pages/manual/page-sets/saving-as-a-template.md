# Saving a page set as a template

A [page set](index.md) that took some work to design can be kept as a **template**, so that you can start other reports from it. A
[template](../templates/index.md) holds the design, without the data.

1. Select the page set in the list.
2. Select **Save As Template** in the panel on the right, or right-click the page set and choose **Save As Template…**. In the
   [page set editor](../page-set-editor/index.md), the **Save as Template** button at the top right does the same.

   The **Save as Template** window opens.

   ![The Save as Template window, with a preview of the page set](images/page-set-save-as-template.png)

3. Enter a **Title** and a **Description**. The title is the name under which the template is listed. If you use the title of a
   template that already exists, the button changes to **Overwrite**, and the window says that the template will be replaced.
4. Choose what the template keeps. See below.
5. Select **Save**. If **Reveal** is switched on, Akhsia shows the template file in your file manager when it has been saved.

Templates are saved with the `.akt` extension, and they appear in the window where you choose a design when you
[add a page set](adding-a-page-set.md).

## What the window shows

On the left is a preview of the template. In its tables, the columns from your [query](../reports/queries.md) are replaced with placeholders, because a
template has no data.

On the right:

| Setting | What it does |
| --- | --- |
| **Include author** | Adds your name to the template. You can enter a name or switch the option off. |
| **Retain linked images** | Keeps the link of any image that was added as a link, so that images on a shared folder stay up to date. |
| **Strip relative path images** and **Convert to absolute paths** | These apply when you keep links. A link that is written relative to the report's folder would not work elsewhere. **Convert to absolute paths** rewrites it as a full path. **Strip relative path images** removes such an image from the template instead. |

**Changes** lists what Akhsia alters when it makes the template. A template is a design without data, so the page set and its
tables are **unlinked from Query 1**, and the columns that came from the query are removed. Everything else is kept: the
[widgets](../page-set-editor/widgets/index.md), their positions, colors, borders and images that were embedded.
