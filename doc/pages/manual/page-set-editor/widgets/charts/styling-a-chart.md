# Styling a chart

A chart is made of **parts**, such as its title, legend and axes, and each part has settings. This page lists the parts, and explains how a setting gets its value: from the theme, from a part above it, or from you.

## The parts of a chart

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

## The settings of the chart itself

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
