# Formats settings

Choose **Edit** > **Preferences**, or press {{ key:preferences }}, and select **Formats**.

![The Formats settings](images/prefs-formats.png)

These settings control how values are formatted in the **Table Layout**. They are not set per column there: every column of the
[Table Layout](../table-layout/index.md) follows them.

They are also the **defaults** for the **Query Table** [widgets](../page-set-editor/widgets/index.md) on your [page sets](../page-sets/index.md). In the [page set editor](../page-set-editor/index.md), each column of a [Query](../reports/queries.md) Table
can override a default with a format of its own. A column set to **Default** follows the rules here, so changing them here changes
it. A column with a format of its own ignores them, and only that column is affected. See
[Query Table](../page-set-editor/widgets/query-table.md#data-type-and-format).

Exports use the same rules, unless you choose **Export Raw Values**, which writes the data exactly as the database returned it.

Each kind of value has its own group below. Where a group has a **Sample**, it shows an example and the result of your choice, so
you can see the effect as you change it.

| Group | What you choose |
| --- | --- |
| **Numbers** | **As is**, **Number**, **Currency**, **Percentage**, **Epoch seconds** or **Epoch milliseconds**. The last two show a number of seconds or milliseconds since 1970 as a date; **Epoch timezone** chooses the zone. Number and currency have a **Template**. |
| **Dates** | **System** follows your locale. Other choices, including **Custom**, use a **Pattern**. |
| **Times** | The same, for the time of day. |
| **Date-Times** | The same, for values with a date and a time. |
| **Durations** | How a length of time is shown, with its own reference window. |
| **Booleans** | **True / False**, **Yes / No**, or **Custom** with a **Label for true** and a **Label for false**. |
| **Strings** | **Trim whitespace** removes spaces at the start and end, and **Case** can leave text **As is** or change it to **Lower case**, **Upper case** or **Title case**. |
| **Null Values** | **Show null as** sets the text for SQL null, which is **NULL** to begin with. Empty text and zero are never treated as null. |

A custom **Pattern** is written with letters for the parts of a date or time. Select the question-mark button beside it for the
reference window, which lists every part with examples. If a pattern is not valid, the **Sample** says so and shows which format is
used in its place until you fix it.
