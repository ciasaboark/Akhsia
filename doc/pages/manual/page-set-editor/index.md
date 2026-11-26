# The page set editor

The **page set editor** is where you design a [page set](../page-sets/index.md): where you put the widgets of a page, and how they look.

To open it, select a page set in the Page Layout and select **Edit Page Set**, or right-click the page set and choose **Edit
Page Set**. The title of the editor, such as **Editing 'US Letter, portrait'**, names the page set that you are working on.
To leave the editor, select the **X** at the left of the title.

![The page set editor](images/editor-overview.png)

## The parts of the editor

The editor has three parts, and a toolbar above them.

- **Page Components**, on the left, lists everything on the page. Select an item in the list to select it on the page.
- The **page** itself is in the middle, as it will be printed.
- The **settings** of the selected item are on the right. When nothing is selected, it reads **No Selection**.

### The toolbar

| Button | What it does |
| --- | --- |
| **X** | Leaves the editor. |
| **Show the page margins as corner marks** | Marks the corners of the area that is inside the margins. |
| **Show the page grid overlay** | Draws a grid over the page, to help you line things up. |
| **Snap objects to the page margin guides** | Makes a widget that you move or resize jump to the margins. |
| **Snap objects to the page grid** | Makes it jump to the lines of the grid. |
| **Snap moving and resizing objects to nearby edges** | Makes it jump to the edges of the other widgets. |
| **Save as Template** | Saves the page set as a [template](../templates/index.md). See [Saving a page set as a template](../page-sets/saving-as-a-template.md). |

## Working in the editor

### Moving around the page

Turn the mouse wheel to zoom in and out. Drag with the right mouse button to pan the view. This does not move anything on the
page.

When a page set makes more than one page, because a table is too long or too wide, the editor shows the pages side by side.

### Page Components

The list of **Page Components** has a toolbar of its own:

| Control | What it does |
| --- | --- |
| **+** | Adds a widget to the page. See [Designing a page set](designing-a-page-set.md). |
| The up and down arrows | Move the selected widget up or down the list. A widget higher in the list is in front of those below it. |

Each widget is listed with an icon and its name. A table has a branch of its own, which lists its headers and columns, so that
you can select one.

### Selecting widgets

Select a widget on the page, or in the list. A selected widget has a frame with handles. Drag the widget to move it, and drag
a handle to change its size.

### The right-click menu

Right-click a widget to open a menu:

| Item | What it does |
| --- | --- |
| **Lock** and **Unlock** | A locked widget cannot be moved or resized by accident. |
| **Stacking** | **Bring to Front**, **Raise**, **Lower** and **Send to Back** change which widgets are in front of which. |
| **Duplicate** | Makes a copy of the widget. |
| **Align…** | Opens a window to place the widget in a corner, along an edge, or in the center of the page or of its margins. |
| **Delete…** | Removes the widget, after asking you to confirm. |

![The menu of a selected widget](images/editor-widget-context-menu.png)

### Undo and redo

**Edit** > **Undo** ({{ key:undo }}) and **Redo** ({{ key:redo }}) take back and repeat the changes that you make in the editor.

## What next

- [Designing a page set](designing-a-page-set.md) describes the steps of building a page.
- [Page widgets](widgets/index.md) describes each widget that you can put on a page.
