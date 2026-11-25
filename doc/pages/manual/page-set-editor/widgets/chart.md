# Chart

A **Chart** draws the data of a query as a picture: bars, lines, slices, a dial. It makes a trend visible at a glance.

![A page with a bar chart, selected in the page set editor](images/widget-chart-editor.png)

## Adding a chart

1. In the page set editor, select **+** above the **Page Components** list and choose **Chart**.
2. Under **Chart type**, choose the kind of chart.
3. Under **Series**, select **+ Add**, and describe the data to draw. See below.
4. Drag the handles of the chart to make it larger.

The tutorial walks through a bar chart, in [Add a chart](../../../tutorial/6-add-a-chart.md).

## Chart types

| Chart type | What it shows |
| --- | --- |
| **Line** | Lines over categories. |
| **Area** | Lines with the area under each filled, alone or stacked. |
| **Bar** | Vertical bars over categories. |
| **Horizontal Bar** | Horizontal bars over categories. |
| **Histogram** | How the values of a column are spread: bars that count the values in each range. |
| **Pie** | Slices of a circle. |
| **Funnel** | Stages of a process, as bars whose widths fall with their values. |
| **Heatmap** | A grid of cells, colored by their value. |
| **Treemap** | Rectangles whose areas are their values, packed to fill the frame. |
| **Radar** | Shapes on a web of axes, one for each category. |
| **Waterfall** | Bars that each start where the previous one ended. |
| **Gauge** | One number, or several, on a dial. |
| **Scatter** | Points placed by two numbers, with an optional third for their size. |

Each type has the settings that suit it. A bar chart has bars, axes and a grid, for example, and a pie has its slices.

## Series

A **series** is one set of data on the chart. A bar chart with one series draws one bar for each month. Select **+ Add** under
**Series** to add one, or the pencil beside a series to edit it. The eye shows or hides it, and the trash can removes it.

The series window has three tabs: **Series**, **Data** and **Preview**.

### The Series tab

![The Series tab of the series window](images/chart-series-series-tab.png)

| Setting | What it does |
| --- | --- |
| **Name (optional)** | The name that the legend shows for the series. Without one, the series is named after its values. |
| **Query** | The query whose result the series draws. Each series chooses its own, so one chart can combine different queries. |

### The Data tab

![The Data tab of the series window](images/chart-series-data-tab.png)

On the left are the **Fields**: the columns of the query, each with its type, *text* or *number*. Drag a field into one of the
boxes on the right, or use the box's menu. The boxes depend on the chart type. For a bar chart:

| Box | What it holds |
| --- | --- |
| **X axis** | The labels along the bottom, such as a month. Required. |
| **Y axis** | The numbers to draw. Required. A column that is not a number can only be counted. |
| **Combine rows** | How rows that share a category become one value: **As is**, **Sum**, **Average**, **Minimum**, **Maximum** or **Count**. |
| **Side** | Whether the numbers are measured on the **Left** or the **Right** axis, so two series of different sizes can share a chart. |
| **Group by** | Draws one bar for each different value of a field. |

Under these, you can limit the data to the rows that you want, with **Filters**, which keep only the values that you tick,
and **Advanced filters**, which keep the values that pass rules such as *starts with* or *greater than*.

The **Preview** tab shows how the chart will look with the data that you have chosen.

## The parts of a chart

Under the chart in the **Page Components** list are its parts, such as **Title**, **Legend**, **Axes**, **Bars**, **Grid**,
**Data Labels** and **Series**. Select one to style it: its fonts, colors and lines.

## Look

At the bottom of the chart's settings:

| Setting | What it does |
| --- | --- |
| **Theme** | The colors of the text, lines and background, such as **Light**. |
| **Padding** | The space around the chart inside its frame. |
| **Background** | The color behind the chart. |
| **Border** | An outline around the chart. |

A **Reset style** button returns a part of the chart to the theme's defaults.
