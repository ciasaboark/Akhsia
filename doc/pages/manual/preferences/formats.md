# Formats settings

Choose **Edit** > **Preferences**, or press {{ key:preferences }}, and select **Formats**.

![The Formats settings](images/prefs-formats.png)

These settings control how values are formatted in the **Table Layout**. They are not set per column there: every column of the
[Table Layout](../table-layout/index.md) follows them.

They are also the **defaults** for the **Query Table** [widgets](../page-set-editor/widgets/index.md) on your [page sets](../page-sets/index.md). In the [page set editor](../page-set-editor/index.md), each column of a Query Table
can override a default with a format of its own. A column set to **Default** follows the rules here, so changing them here changes
it. A column with a format of its own ignores them, and only that column is affected. See
[Query Table](../page-set-editor/widgets/query-table.md#data-type-and-format).

Exports use the same rules, unless you choose **Export Raw Values**, which writes the data exactly as the database returned it.


A format changes how a value is **shown**. The value itself is never changed, so a table that is sorted, copied or exported still
works from the original data. Copying with **Copy As** > **Raw Values** and exporting with **Export Raw Values** give you the values as the
database returned them.

## Where a column's format comes from

Akhsia uses the first of these that is valid:

1. The column's own format, if it has one. This is only possible in a Query Table on a page.
2. The application's format for the type of value, which is set here.
3. A built-in default.

A format that is not valid is skipped, and the settings window warns you. The built-in defaults are always valid, so a value always
has something to show.

The settings are kept on each computer. A report whose columns are set to **Default** shows with the settings of the computer that opens it.

A value that does not fit its column is shown exactly as it came. The text `abc` in a column that is formatted as a number stays `abc`,
and the rest of the column is still formatted.

## The groups

Each kind of value has its own group in the window. Where a group has a **Sample**, it shows an example and the result of your
choice, so you can see the effect as you change it. If a format is not valid, the **Sample** says so, and shows which format is used until you fix it.

| Group | Page |
| --- | --- |
| **Numbers** | [Number formats](formats-numbers.md): As is, Number, Currency, Percentage, and epoch values |
| **Dates**, **Times** and **Date-Times** | [Date and time formats](formats-dates-and-times.md) |
| **Durations**, **Booleans**, **Strings** and **Null Values** | [Other values](formats-other-values.md) |
