# Page widgets

A **widget** is one item on a page: a title, a table, a chart, a picture. A page set is made of widgets, and each kind of widget
has its own page in this section.

To add a widget, open the [page set editor](../index.md), select **+** above the **Page Components** list, and choose its kind
from the menu.

| Widget | What it is for |
| --- | --- |
| [Text](text.md) | A piece of text that you write |
| [Report Title](report-title.md) | The title of the report |
| [Database Name](database-name.md) | The name of the database that a query reads |
| [Page Number](page-number.md) | The number of the page |
| [Current Date](current-date.md) | The date and time at which the report was produced |
| [Line](line.md) | A straight line, to separate parts of a page |
| [Image](image.md) | A picture, such as a logo |
| [Watermark](watermark.md) | Words printed faintly across the page |
| [Query Table](query-table.md) | The rows of a query, as a table |
| [Chart](charts/index.md) | A query's data drawn as a chart |

## What every widget has

Select a widget, on the page or in the **Page Components** list, and its settings appear on the right. Besides its own
settings, every widget has these:

| Setting | What it does |
| --- | --- |
| **Alignment**: **X** and **Y** | Where the widget is on the page, measured from its **Origin**. |
| **Size**: **Width** and **Height** | How large it is. |
| **Origin** | The point of the widget that **X** and **Y** refer to: a corner, the middle of an edge, or the center. |
| **Lock** | The padlock at the top of the settings. A locked widget cannot be moved or resized by accident. |
| **Delete Widget** | Removes the widget. |

## Which widget is in front

Widgets on a page can overlap, such as a watermark behind a table, or a logo on top of a colored band. When they do, Akhsia has to
decide which is drawn on top. Each widget has a **z-index**: a number for its place in the stack, like sheets of paper laid on a
table. A widget with a higher z-index is laid on top of those with a lower one, and hides the part that they share.

You do not enter the number yourself. The z-index follows the order of the **Page Components** list in the
[page set editor](../index.md): **the widget at the top of the list is in front, and the one at the bottom is at the back**. To bring
a widget forward, move it up the list with the arrow above it. The right-click menu's **Stacking** commands, **Bring to Front**,
**Raise**, **Lower** and **Send to Back**, move a widget in the list for you. See
[Designing a page set](../designing-a-page-set.md).

Positions and sizes are measured in the units of the page set, such as inches. You can drag a widget on the page, or enter
numbers for an exact position. See [Designing a page set](../designing-a-page-set.md).
