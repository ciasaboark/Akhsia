# Series and data

A chart draws its **series**, and each series says which query and which columns to draw. This page describes how to add and edit a series, and how to limit its data.

## What a series is

A chart has no data of its own. It draws its **series**, and each series reads **one query** of the report. A chart with no
series has nothing to draw, and a series whose [query](../../../reports/queries.md) has been deleted is left without data.

Every kind of chart works this way, though some give the series another name:

| Chart type | What a series is called |
| --- | --- |
| Line, Area, Bar, Horizontal Bar, Histogram, Heatmap, Treemap, Funnel, Radar, Waterfall, Scatter | **Series** (as in **Line Series** or **Bar Series**) |
| Pie | **Pie Ring**: each series is one ring |
| Gauge | **Gauge Value**: each series is one number on the dial |

Because every series chooses its own query, one chart can bring together data from different queries. The **Page Components**
list shows which queries a chart reads. A chart that reads one query is listed as `Bar Chart <Query 1>`, and one that reads
several as `Bar Chart <2 queries>`.

A chart is drawn from the current results of its queries. When the report is refreshed, or its [prompts](../../../reports/prompts.md) are answered again, the
chart is drawn again with the new data.

## Series ask for columns

For each series, you say which column of the query plays each part. The parts, called *boxes* on the **Data** tab, depend on the
chart type: a line chart needs the labels along the bottom and the numbers to draw, a heatmap needs the columns, the rows and
the value of each cell. Each type's page lists them. Most have a **Group by** box, which splits one series into several.


Under **Series** in the chart's settings, select **+ Add** to add a series, the pencil beside a series to edit it, the eye to
show or hide it, and the trash can to remove it. The series window has three tabs: **Series**, **Data** and **Preview**.

## The Series tab

![The Series tab of the series window](images/chart-series-series-tab.png)

| Setting | What it does |
| --- | --- |
| **Name (optional)** | The name that the legend shows for the series. Without one, the series is named after its values. |
| **Query** | The query whose result the series draws. |

## The Data tab

![The Data tab of the series window](images/chart-series-data-tab.png)

On the left are the **Fields**: the columns of the query, each with its type, *text* or *number*. Drag a field into one of the
boxes on the right, or use the box's menu. For a bar chart:

| Box | What it holds |
| --- | --- |
| **X axis** | The labels along the bottom, such as a month. Required. Its **Format** options say how a value is written. |
| **Y axis** | The numbers to draw. Required. A column that is not a number can only be counted. |
| **Combine rows** | How rows that share a category become one value: **As is**, **Sum**, **Average**, **Minimum**, **Maximum** or **Count**. Every type has it except the scatter chart, where each row is a point. |
| **Side** | Whether the numbers are measured on the **Left** or the **Right** axis, so that two series of different sizes can share a chart. |
| **Group by** | Draws one bar, line or shape for each different value of a field. |

### The format of a field

Each box has a **Format** section, closed to begin with. Open it to choose the **Data Type** of the field and how its values are written,
with the same choices as a column of a [Query Table](../query-table.md#data-type-and-format). The type starts as the one that the database
reported for the column. For a column with no reported type, Akhsia guesses it from the values. The format starts as **Default**, the
rule from the [Formats settings](../../../preferences/formats.md). Once a type is set, the title of the section shows it, such as **Format · Date**.

Choose a type yourself when the guess is wrong. A value that cannot be converted to the chosen type is shown as it came.

## Filters

Below the boxes you can limit the data to the rows that you want:

- **Filters** list the values of a field with a check box beside each. Only the rows whose value is ticked are drawn. **Search
  values** finds one in a long list, **Include new values** decides whether a value that appears later is drawn, and **Clear
  Filters** removes them.
- **Advanced filters** keep the values that pass rules, such as *starts with*, *greater than* or *this week*. Select **Add a
  rule**, choose a column and a rule, and switch on **Ignore case** for text. **Clear rules** removes them.

## The Preview tab

Shows how the chart will look with the data that you have chosen, before you apply it.

## Entries

When a series uses **Group by**, each different value becomes an *entry*: one region's line, one slice of a pie. Entries are
listed under their series in the **Page Components** list. Select one to set its own **Colour**, give it a **Label (optional)**
for the legend, hide it, or change its line settings. A list of all the entries of a series, including ones whose value has
gone from the data, can also be opened; an entry that is no longer in the data can be deleted there.

Some series have **Keep the current colours**, which gives each entry now in the data the colour that it has, so the colours stay
put when values come and go.
