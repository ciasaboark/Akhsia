# Editing a template

Open the **Manage Templates** window, hold the pointer over a [template](index.md), and select **Edit**. The template opens in an editor
window of its own, next to the report that you are working on.

![The template editor](images/template-editor.png)

The editor is the same as the [page set editor](../page-set-editor/index.md): the **Page Components** on the left, the page in
the middle, and the settings of what you select on the right. Everything described there, from adding [widgets](../page-set-editor/widgets/index.md) to the toolbar
that helps you line them up, works here too.

## Differences from the page set editor

- The title of the window is the name of the template. A dot before the name means that it has changes that you have not
  saved.
- The editor has **Undo** and **Redo** buttons at the top left.
- A **Save** button, with a menu, at the top left saves your changes.
- There are no real data. A table shows sample rows, in columns called **Column 1**, **Column 2** and so on, so that you can
  see how the design looks.

## Name, author and description

Select the pencil beside the name to open **Template Details**:

![The Template Details window](images/template-editor-details.png)

| Field | What it is |
| --- | --- |
| **Name** | What the template is called in lists. A template must have one. |
| **Author** | Who made it. Optional. |
| **Description** | What it is for, up to 500 characters. It is shown on the template's card. |

## Page properties

Select **Page Properties** at the top right to change the page itself:

![The Page Properties window](images/template-editor-page-properties.png)

You can change the **Page Size**, the **Orientation**, the **Units**, and the four **Margins**. Akhsia warns you if the margins
leave no room on the page.

## Saving

| Command | What it does |
| --- | --- |
| **Save** | Saves your changes to the template. |
| **Save As…** ({{ key:save-as }}) | Saves a copy under another name, and leaves the original as it was. It is in the menu beside **Save**. |

If you close the editor with unsaved changes, Akhsia asks **Save changes before closing?**. Choose **Save Changes**, **Discard
Changes** or **Cancel**.

If the template was deleted while you had it open, Akhsia says so and suggests **Save As…** to keep what you have.

## Changing a template does not change reports

A [page set](../page-sets/index.md) that was made from a template is its own copy. Changing the template afterwards does not alter page sets that you
already made from it, and changing a page set does not alter the template.
