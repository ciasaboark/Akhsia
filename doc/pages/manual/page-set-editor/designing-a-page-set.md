# Designing a page set

This page describes the ordinary steps of building a page: adding widgets, placing them, and checking the result.

## Begin with a design

You rarely need to start from nothing. When you [add a page set](../page-sets/adding-a-page-set.md), begin with a standard
[template](../templates/index.md) or one of your own. It already has a title, the date, a table and a page number, and you change what you want. To
begin from an empty page, choose **Start with a blank page →**.

## Add a widget

1. Select **+** above the **Page Components** list.
2. Choose the kind of widget. See [Page widgets](widgets/index.md) for what each one is.

The widget appears on the page, selected, with its settings on the right. Most widgets begin in a sensible place, which you
then move.

## Move and resize a widget

You can place a widget in two ways.

- **Drag it.** Select the widget on the page, drag it to where you want it, and drag the handles at its edges and corners to
  change its size.
- **Enter its position.** In the settings on the right, enter numbers for **X** and **Y**, for the distance from the edge of the
  page, and for **Width** and **Height**. Select a number, type the new value, and press Tab. This is the way to place
  something exactly.

The **Origin** in a widget's settings is the point of the widget that **X** and **Y** refer to: a corner, the middle of an
edge, or the center.

### Align a widget

Right-click a widget and choose **Align…** to put it in a corner, along an edge, or in the center, in one step. The **Align Widget**
window shows the page with nine places to choose from, and says what the widget will do, such as *Center the widget within the margins*.
Switch on **Ignore margins** to align to the edge of the page instead.

![The Align Widget window](images/editor-align.png)

### Snapping and the grid

The toolbar above the page has buttons that make placing things easier. Switch them on and off as you work:

- **Show the page grid overlay** draws a grid over the page, so you can see how things line up.
- **Snap objects to the page grid**, **Snap objects to the page margin guides** and **Snap moving and resizing objects to nearby
  edges** make a widget jump to the grid, the margins, or the edges of the other widgets as you drag it.
- **Show the page margins as corner marks** shows where the margins are.

## Arrange the widgets

Widgets can overlap, and the one that is in front hides the ones behind it. How far forward a widget is, is its **z-index**, which
follows the order of the **Page Components** list: the widget at the top is in front. See
[Which widget is in front](widgets/index.md#which-widget-is-in-front).

To change the order, move the selected widget up or down with the arrows above the list, or right-click it and use **Stacking**:
**Bring to Front**, **Raise**, **Lower** or **Send to Back**.

To avoid moving a finished widget by accident, right-click it and choose **Lock**. **Unlock** frees it again.

## Copy and remove widgets

- **Duplicate**, in the right-click menu, makes a copy of a widget. This is quick for a second column of text or a second line.
- **Delete…**, in the same menu, or **Delete Widget** in the settings, removes a widget after you confirm.
- **Edit** > **Undo** and **Redo** take back and repeat what you did.

## Check the result

Leave the editor with the **X** at the left of its title. The [page set](../page-sets/index.md) opens in the page viewer, which shows the pages as they will
be printed, with the real data. To see how a page set looks with different data, change the answer to a [prompt](../reports/prompts.md) with
{{ key:show-prompt }}.

Because a table can continue over several pages, look at all of them before you print. See [Tables that span several
pages](widgets/query-table.md#tables-that-span-several-pages).

## Page size and margins

A page set's size, orientation, units and margins are not set in the editor, but on the page set itself. Select the page set in
the list, and change them in the panel on the right. See [Selecting a page set](../page-sets/selecting-a-page-set.md).
