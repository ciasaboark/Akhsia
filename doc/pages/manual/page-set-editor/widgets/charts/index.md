# Charts

A **Chart** widget draws data as a picture: lines, bars, slices, a dial. It makes a trend, a share or an outlier visible at a
glance, which a table of numbers does not.

A chart is a widget like the others: you place, size and align it as described in [Page widgets](../index.md). This page
describes what all charts have in common. Each [chart type](#the-chart-types) then has a page of its own, with an example and
every one of its parts and settings.

![A page with a bar chart, selected in the page set editor](images/widget-chart-editor.png)

## Adding a chart

1. In the page set editor, select **+** above the **Page Components** list and choose **Chart**.
2. Under **Chart type**, choose the kind of chart.
3. Under **Series**, select **+ Add**, and say which data to draw. See [Series and data](#series-and-data).
4. Drag the handles of the chart to make it larger, and style its parts. See [The parts of a chart](#the-parts-of-a-chart).

The tutorial walks through a bar chart, in [Add a chart](../../../../tutorial/6-add-a-chart.md).

## The chart types

| Chart type | What it shows |
| --- | --- |
| [Line Chart](line.md) | Lines over categories, to follow a trend. |
| [Area Chart](area.md) | Lines with the area under each filled, alone or stacked. |
| [Bar Chart](bar.md) | Vertical bars over categories. |
| [Horizontal Bar Chart](horizontal-bar.md) | Horizontal bars, for long labels and ranked lists. |
| [Histogram](histogram.md) | How the values of a column are spread: bars that count the values in each range. |
| [Pie Chart](pie.md) | Slices of a circle, and rings, roses and half rings. |
| [Funnel Chart](funnel.md) | The stages of a process, as bars whose widths fall with their values. |
| [Heatmap](heatmap.md) | A grid of cells, colored by their value. |
| [Treemap](treemap.md) | Rectangles whose areas are their values, packed to fill the frame. |
| [Radar Chart](radar.md) | Shapes on a web of axes, one for each category. |
| [Waterfall Chart](waterfall.md) | Bars that each start where the previous one ended. |
| [Gauge Chart](gauge.md) | One number, or several, on a dial. |
| [Scatter Chart](scatter.md) | Points placed by two numbers, with an optional third for their size. |

## What all charts have in common

### Data comes from series

A chart has no data of its own. It draws its **series**, and each series reads **one query** of the report. A chart with no
series has nothing to draw, and a series whose query has been deleted is left without data.

Every kind of chart works this way, though some give the series another name:

| Chart type | What a series is called |
| --- | --- |
| Line, Area, Bar, Horizontal Bar, Histogram, Heatmap, Treemap, Funnel, Radar, Waterfall, Scatter | **Series** (as in **Line Series** or **Bar Series**) |
| Pie | **Pie Ring**: each series is one ring |
| Gauge | **Gauge Value**: each series is one number on the dial |

Because every series chooses its own query, one chart can bring together data from different queries. The **Page Components**
list shows which queries a chart reads. A chart that reads one query is listed as `Bar Chart <Query 1>`, and one that reads
several as `Bar Chart <2 queries>`.

A chart is drawn from the current results of its queries. When the report is refreshed, or its prompts are answered again, the
chart is drawn again with the new data.

### Series ask for columns

For each series, you say which column of the query plays each part. The parts, called *boxes* on the **Data** tab, depend on the
chart type: a line chart needs the labels along the bottom and the numbers to draw, a heatmap needs the columns, the rows and
the value of each cell. Each type's page lists them. Most have a **Group by** box, which splits one series into several.

### The parts of a chart

Under the chart in the **Page Components** list are its parts. Every chart has a **Title** and a **Series** part, and the other
parts depend on the type:

| Chart type | Series is called | Parts |
| --- | --- | --- |
| [Line Chart](line.md) | Line Series | Title, Legend, Axes (X Axis, Y Axis), Grid, Data Labels |
| [Area Chart](area.md) | Area Series | Title, Legend, Axes (X Axis, Y Axis), Areas, Grid, Data Labels |
| [Bar Chart](bar.md) | Bar Series | Title, Legend, Axes (X Axis, Y Axis), Bars, Grid, Data Labels |
| [Horizontal Bar Chart](horizontal-bar.md) | Bar Series | Title, Legend, Axes (X Axis, Y Axis), Bars, Grid, Data Labels |
| [Histogram](histogram.md) | Histogram Series | Title, Legend, Axes (X Axis, Y Axis), Bins, Grid |
| [Pie Chart](pie.md) | Pie Ring | Title, Legend, Pie, Data Labels |
| [Funnel Chart](funnel.md) | Funnel Series | Title, Legend, Funnel, Data Labels |
| [Heatmap](heatmap.md) | Heatmap Series | Title, Axes (X Axis, Y Axis), Heatmap |
| [Treemap](treemap.md) | Treemap Series | Title, Legend, Treemap |
| [Radar Chart](radar.md) | Radar Series | Title, Legend, Y Axis, Radar |
| [Waterfall Chart](waterfall.md) | Waterfall Series | Title, Axes (X Axis, Y Axis), Bars, Grid, Data Labels |
| [Gauge Chart](gauge.md) | Gauge Value | Title, Legend, Gauge, Data Labels |
| [Scatter Chart](scatter.md) | Scatter Series | Title, Legend, Axes (X Axis, Y Axis), Scatter, Grid |

The common parts are:

| Part | What it is |
| --- | --- |
| **Title** | The title and the subtitle. |
| **Legend** | The key that names the series. |
| **Axes**, with **X Axis** and **Y Axis** | The lines and labels along the sides. **Axes** holds the settings that both have. |
| **Grid** | The lines behind the data. |
| **Data Labels** | The values written on the data. |
| **Series** | The data that is drawn. Each series is listed under it. |

Select a part to see its settings on the right. Under the settings of every part is a **Reset style** button, which takes away
every value that you set on that part.

![The Axes part of a bar chart, and the list of the chart's parts](images/chart-axes.png)

### The settings of the chart itself

Select the chart itself, at the top of its list of parts, for the settings of the whole chart. Every chart has:

| Setting | What it does |
| --- | --- |
| **Chart type** | The kind of chart. |
| **Theme** | The colors of the text, lines and background, as a set: **Light**, **Dark**, **Ant**, **Vintage**, **Shine**, **Walden**, **Westeros**, **Chalk**, **Grafana** or **Shadcn**. |
| **Padding** | The space around the chart inside its frame. |
| **Background** | The color behind the chart. |
| **Border** | An outline around the chart. |

Line, area and radar charts also have a **Line width** here, for every line in the chart. A chart also has the settings that
every widget has: its position, its size and its origin.

## Where a setting's value comes from

Every setting in a chart's settings panel has a status line under its name that says where its value comes from:

- **Theme default**: nobody has set it, so the chart uses the theme's own value.
- **Set by** *a component*: the value comes from a component above this one, such as **Set by Axes**.
- **Can be overridden by** *components*: this component's own value reaches the components below it, which may set a value of their own.

A setting that you change is marked with a dot, and the dot becomes an undo button when you point at the row. Select it to take your value away, and the setting goes back to the value it had before. **Reset style** at the bottom of a panel does that for every setting of the component.

### Overrides

Most parts have nothing below them, so a setting is either the theme's default or your own value. Two parts have a hierarchy:

**Axes → X Axis and Y Axis.** A setting that both axes have can be set once on **Axes**. Each axis uses it unless it has a
value of its own. The shared settings are the label **Size** and **Colour**, **Show the axis**, and the axis **Line colour** and
**Line width**.

![The Axes panel with a label size of 12, which says it can be overridden by X Axis and Y Axis](images/chart-axes-set.png)

On **X Axis** the same setting reads **Set by Axes**. Set a value there and it overrides the one from **Axes** for that axis
alone.

![The X Axis panel, where the label size is set by Axes](images/chart-x-axis-inherited.png)

**Series → a series → its entries.** Settings such as the line style, markers and highlights can be set for every series on
**Series**, for one series, and for one entry of it. The most specific value wins, and a series or entry that has no value of its
own takes the nearest one above it.

![The Series part, with its highlights](images/chart-series-component.png)

If no value is set on any level, the theme's default is used.

## Series and data

Under **Series** in the chart's settings, select **+ Add** to add a series, the pencil beside a series to edit it, the eye to
show or hide it, and the trash can to remove it. The series window has three tabs: **Series**, **Data** and **Preview**.

### The Series tab

![The Series tab of the series window](images/chart-series-series-tab.png)

| Setting | What it does |
| --- | --- |
| **Name (optional)** | The name that the legend shows for the series. Without one, the series is named after its values. |
| **Query** | The query whose result the series draws. |

### The Data tab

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

### Filters

Below the boxes you can limit the data to the rows that you want:

- **Filters** list the values of a field with a check box beside each. Only the rows whose value is ticked are drawn. **Search
  values** finds one in a long list, **Include new values** decides whether a value that appears later is drawn, and **Clear
  Filters** removes them.
- **Advanced filters** keep the values that pass rules, such as *starts with*, *greater than* or *this week*. Select **Add a
  rule**, choose a column and a rule, and switch on **Ignore case** for text. **Clear rules** removes them.

### The Preview tab

Shows how the chart will look with the data that you have chosen, before you apply it.

### Entries

When a series uses **Group by**, each different value becomes an *entry*: one region's line, one slice of a pie. Entries are
listed under their series in the **Page Components** list. Select one to set its own **Colour**, give it a **Label (optional)**
for the legend, hide it, or change its line settings. A list of all the entries of a series, including ones whose value has
gone from the data, can also be opened; an entry that is no longer in the data can be deleted there.

Some series have **Keep the current colours**, which gives each entry now in the data the colour that it has, so the colours stay
put when values come and go.

## The chart types in detail

Each type has a page with an example, the data that it needs, and every one of its parts and settings:
[Line](line.md), [Area](area.md), [Bar](bar.md), [Horizontal Bar](horizontal-bar.md), [Histogram](histogram.md),
[Pie](pie.md), [Funnel](funnel.md), [Heatmap](heatmap.md), [Treemap](treemap.md), [Radar](radar.md),
[Waterfall](waterfall.md), [Gauge](gauge.md) and [Scatter](scatter.md).
