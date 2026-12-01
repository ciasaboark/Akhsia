# The page viewer

The **page viewer** shows the pages of one [page set](index.md) as they will be printed or exported. Open it by double-clicking a page
set in the list. See [Selecting a page set](selecting-a-page-set.md). Select **‹ Page sets** at the left of the toolbar to go back to the list.

The viewer is for looking. To change what is on a page, use the [page set editor](../page-set-editor/index.md).

## The pages and sheets

The pages are laid out in a grid, in reading order: from left to right, and then from top to bottom. A table that is too wide for one
page continues on a **sheet** beside the first, so one page can be several sheets wide. See
[Tables that span several pages](../page-set-editor/widgets/query-table.md).

Select a sheet to select it. A blue frame marks the selected sheet, and the **status line** under the pages says where it is:

> **Page 1A · sheet 1 of 4 · row 1, column A**

Page numbers count the rows of the grid, and the letters name the sheets along a row. The status line always uses letters, whatever
**Number Style** the [Page Number](../page-set-editor/widgets/page-number.md) widget uses.

## Zooming

The buttons in the toolbar change the size of the pages.

![The toolbar of the page viewer, with the custom zoom prompt open](images/viewer-zoom-custom.png)

| Button | What it does |
| --- | --- |
| **Zoom out** and **Zoom in** | Change the size one step at a time. |
| **Zoom to the original size** | Shows the pages at 100%. |
| **Zoom to fit the available width** | Sizes the pages to the width of the window, and keeps them that way as the window changes size. This is how the viewer starts. |
| **Enter a zoom level** | Opens a small prompt where you type a percentage and select **Apply**. |

The zoom can be anything from 25% to 500%. The button that matches the way you chose the zoom is shown as pressed. When you zoom in
steps, none is.

You can also zoom with the mouse or the keyboard:

- Hold **Ctrl** (**Command** on a Mac) and turn the mouse wheel, or pinch on a touchpad or touchscreen.
- Press **+** or **-** on the keyboard, and **0** to return to the original size.

## Moving around

- Turn the mouse wheel to scroll through the pages.
- Press the arrow keys to move the selection to the sheet beside, above or below it.
- Press **Page Up** and **Page Down** to step from one page to the next.
- Press **Ctrl+Page Up** and **Ctrl+Page Down** to move to the previous and next page set of the report. The name of the page set at the
  top of the toolbar changes to match. It is also a drop-down that lists them all.

## The page minimap

The column of small pictures at the right edge is the **page minimap**. It shows every sheet of the page set at once, with a box
over the part that you are looking at. Select a sheet in it to go there. This is the quickest way through a long table.

Choose **View** > **Show Page Minimap** to hide it or show it again.

## Continuous and single page

**View** > **Layout** chooses how the pages are shown.

| Layout | What it does |
| --- | --- |
| **Continuous** | All the pages are in one scrolling grid. This is the default. |
| **Single Page** | One page is shown at a time. The mouse wheel steps from page to page, and the zoom buttons are unavailable. |
