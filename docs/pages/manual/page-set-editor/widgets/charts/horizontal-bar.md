# Horizontal Bar Chart

A horizontal bar chart is a bar chart on its side. It suits long labels and ranked lists, because the names have room to be read.

![A horizontal bar chart](images/horizontal-bar-1.png)

*A ranked list: the query sorts and takes the first ten, and the chart draws one bar for each. The labels show the numbers, since a ranking is read from them.*

To add one, choose **Horizontal Bar Chart** under **Chart type** in the [settings of a chart](index.md#adding-a-chart).

## What it needs from the data

On the **Data** tab of the series window, drag the columns of the query into these boxes:

| Box | Required | What it holds |
| --- | --- | --- |
| **Categories** | Yes | The labels down the side. |
| **Values** | Yes | The numbers to draw. A column that is not a number can only be counted. |
| **Group by** | No | Draws one bar for each different value of a field. |

See [Series and data](series-and-data.md) for the other settings on that tab: **Combine rows**, **Filters** and **Advanced filters**.

## More examples

![Example 2: a horizontal bar chart](images/horizontal-bar-2.png)

*Two bars for each region, one for each channel that ships. Store sales are left out by the query because they are taken home the same day.*

![Example 3: a horizontal bar chart](images/horizontal-bar-3.png)

*Stacking puts the total of a region at the end of its bar, and the colours show what it is made of.*

## Good to know

- **Stacking.** The **Bars** component has **Stacking**, as for a bar chart.
- The categories are on the left, so the series window names them **Categories** and **Values** instead of the x and y axis.

## The parts of a horizontal bar chart

The **Page Components** list shows these parts under the chart. Select one to change its settings. How a setting gets its value is explained in [Styling a chart](styling-a-chart.md#where-a-settings-value-comes-from).

**Title**, **Legend**, **Axes**, with **X Axis** and **Y Axis** under it, **Bars**, **Grid**, **Data Labels** and **Series**.

The settings of the chart as a whole, which you see when you select the chart itself, are:

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Look | **Theme** | The colours of the text, lines and background. | Light, Dark, Ant, Vintage, Shine, Walden, Westeros, Chalk, Grafana, Shadcn |
| Look | **Padding** | Space around the chart inside its frame. | 0 to 60 (default: 5) |

The chart widget also has a **Background** color and a **Border**, like any widget, and a **Reset style** button.

### Title

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Title | **Text** | Leave empty for no title. | Text |
| Title | **Size** | The size of the title text, in points. | 6 to 72 (default: 18) |
| Title | **Bold** | Whether the title is bold. | On or off (default: on) |
| Title | **Colour** | The color of the title. | A color (default from the theme) |
| Title | **Alignment** | Where the title sits across the chart. | Left, Centre, Right |
| Subtitle | **Text** | Shown under the title; leave empty for none. | Text |
| Subtitle | **Size** | The size of the title text, in points. | 6 to 72 (default: 14) |
| Subtitle | **Colour** | The color of the title. | A color (default from the theme) |
| Subtitle | **Alignment** | Where the title sits across the chart. | Left, Centre, Right |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Legend

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Legend | **Show the legend** | Shows or hides the legend. | On or off (default: on) |
| Legend | **Position** | Which side of the chart the legend is on. | Top, Bottom, Left, Right |
| Legend | **Show each entry once** | Entries with the same text and colour are listed once; the others of them are left out of the legend only. | On or off (default: off) |
| Legend | **Alignment** | Where the legend sits along that side. | Left, Centre, Right |
| Legend | **Marker** | The shape drawn beside each name. | Line with a dot, Rectangle, Rounded rectangle, Circle |
| Text | **Size** | The size of the legend text, in points. | 6 to 72 (default: 14) |
| Text | **Colour** | The color of the legend text. | A color (default from the theme) |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Axes

The **Axes** part holds the settings that both axes have. It is the parent of **X Axis** and **Y Axis**.

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Labels | **Size** | The size of the labels, in points. | 6 to 72 (default: 14) |
| Labels | **Colour** | The color of the labels. | A color (default from the theme) |
| Axis | **Show the axis** | Shows or hides the axis. | On or off (default: on) |
| Axis | **Line colour** | The color of the axis line. | A color (default from the theme) |
| Axis | **Line width** | The thickness of the axis line, in points. | 0.5 to 10 (default: 1) |

**Overrides.** A value set on **Axes** is used by both axes, so its status line reads **Can be overridden by X Axis and Y Axis**. On an axis, a setting that comes from **Axes** reads **Set by Axes**. Set a value on the axis itself to override the one from **Axes** for that axis only; the axis then has a value of its own. If no value is set on either, the theme's default is used.

### X Axis

Settings that both axes share (see **Axes** above) take their value from **Axes** until you set one here. The rest belong to this axis alone.

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Labels | **Prefix** | Text put before each label. | Text |
| Labels | **Suffix** | Text put after each label. | Text |
| Labels | **Order** | Numbers and dates go by value; text goes by its letters and digits as written. | As in the data, Ascending, Descending |
| Labels | **Size** | The size of the labels, in points. | 6 to 72 (default: 14) |
| Labels | **Colour** | The color of the labels. | A color (default from the theme) |
| Labels | **Rotation** | Degrees; tilt the labels when they are long. | 0 to 90 (default: 0) |
| Labels | **When they do not fit** | What the chart does when the labels are too long to show. | Leave some out, Rotate them, Cut them short |
| Axis | **Show the axis** | Shows or hides the axis. | On or off (default: on) |
| Axis | **Title** | Written under the labels. | Text |
| Axis | **Line colour** | The color of the axis line. | A color (default from the theme) |
| Axis | **Line width** | The thickness of the axis line, in points. | 0.5 to 10 (default: 1) |
| Axis | **Leave a gap at the ends** | Points sit in the middle of their category. | On or off (default: on) |

### Y Axis

Settings that both axes share (see **Axes** above) take their value from **Axes** until you set one here. The rest belong to this axis alone.

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Labels | **Prefix** | Text put before each label. | Text |
| Labels | **Suffix** | Text put after each label. | Text |
| Labels | **Size** | The size of the labels, in points. | 6 to 72 (default: 14) |
| Labels | **Colour** | The color of the labels. | A color (default from the theme) |
| Axis | **Show the axis** | Shows or hides the axis. | On or off (default: on) |
| Axis | **Title** | A title written beside the axis. | Text |
| Axis | **Smallest value** | Empty is worked out from the data. | A number, or empty for automatic |
| Axis | **Largest value** | Empty is worked out from the data. | A number, or empty for automatic |
| Axis | **Scale** | Whether equal steps along the axis are equal amounts (**Linear**) or equal ratios (**Logarithmic**). | Linear, Logarithmic |
| Axis | **Upside down** | The largest values at the bottom. | On or off (default: off) |
| Axis | **Line colour** | The color of the axis line. | A color (default from the theme) |
| Axis | **Line width** | The thickness of the axis line, in points. | 0.5 to 10 (default: 1) |

### Bars

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Bars | **Stacking** | How the bars of a group stand together. | Side by side, Stacked, Stacked, as shares of the whole |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Grid

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Grid | **Show the grid** | Shows or hides the grid lines behind the data. | On or off (default: on) |
| Grid | **Colour** | The color of the grid lines. | A color (default from the theme) |
| Grid | **Line width** | The thickness of the grid lines, in points. | 0.5 to 10 (default: 1) |
| Grid | **Line style** | Whether the grid lines are solid, dashed or dotted. | Solid, Dashed, Dotted |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Data Labels

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Data labels | **Show the value of each point** | Writes each point's value on the chart. | On or off (default: off) |
| Text | **Size** | The size of the labels, in points. | 6 to 72 (default: 14) |
| Text | **Colour** | The color of the labels. | A color (default from the theme) |
| Text | **Bold** | Whether the labels are bold. | On or off (default: off) |
| Data labels | **Hide labels that overlap** | Leaves out a label that would be written over another. | On or off (default: off) |
| Data labels | **Position** | Where the value is written on a bar. | Beside the end, Beside the start, Inside the bar |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Series

The **Series** part is the parent of the chart's series. Each series is a **Horizontal Bar Series**, listed under it by name.

![The list of parts, with Series open to show its series](images/chart-series-expanded.png)

Select a series to change it. Every series has:

| Setting | What it does |
| --- | --- |
| **Show in the chart** | Leaves the series out without deleting it. |
| **Name (optional)** | What the legend calls the series. |
| **Colour** | The series' color. |

A horizontal bar chart has no other settings for a series: how it looks is decided by the parts above.

A series can be split into entries with **Group by**. Each entry has its own colour and label, and can be hidden.

