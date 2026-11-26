# Heatmap

A heatmap is a grid of cells colored by a number. It shows where values are high or low across two things at once. Each row of the query is one observation, and the chart combines those that fall in the same cell.

![A heatmap](images/heatmap-1.png)

*Counting: every ticket is a row, and the **Count** setting makes each cell the number of tickets that arrived in that three-hour block of that weekday.*

To add one, choose **Heatmap** under **Chart type** in the [settings of a chart](index.md#adding-a-chart).

## What it needs from the data

On the **Data** tab of the series window, drag the columns of the query into these boxes:

| Box | Required | What it holds |
| --- | --- | --- |
| **Columns** | Yes | One column of the grid for each different value. |
| **Rows** | Yes | One row of the grid for each different value. |
| **Values** | Yes | The number in each cell. The rows of a cell are added up, and anything but numbers can only be counted. |

See [Series and data](series-and-data.md) for the other settings on that tab: **Combine rows**, **Filters** and **Advanced filters**.

## More examples

![Example 2: a heatmap](images/heatmap-2.png)

*The same grid with a different question: the average minutes to resolve, so a dark cell means slow and not busy. The colors go from blue to red.*

![Example 3: a heatmap](images/heatmap-3.png)

*The query counts only high-priority tickets and fills in the empty cells with zero. The color scale is cut into four steps with round cells.*

![Example 4: a heatmap](images/heatmap-4.png)

*Not about time of day: quarters across, regions down. The scale has fixed ends, $150k to $450k, so another year would be drawn on the same scale.*

## Good to know

- **The scale.** **Lowest value** and **Highest value** choose the two colors, and the cells go smoothly between them. **Value at the lowest color** and **Value at the highest color** fix the ends of the scale, so a second chart can be drawn on the same one.

## The parts of a heatmap

The **Page Components** list shows these parts under the chart. Select one to change its settings. How a setting gets its value is explained in [Styling a chart](styling-a-chart.md#where-a-settings-value-comes-from).

**Title**, **Axes**, with **X Axis** and **Y Axis** under it, **Heatmap** and **Series**.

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

On a heatmap the x axis labels the columns, and the y axis labels the rows.

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Labels | **Prefix** | Text put before each label. | Text |
| Labels | **Suffix** | Text put after each label. | Text |
| Labels | **Size** | The size of the labels, in points. | 6 to 72 (default: 14) |
| Labels | **Colour** | The color of the labels. | A color (default from the theme) |
| Labels | **Rotation** | Degrees; tilt the labels when they are long. | 0 to 90 (default: 0) |
| Axis | **Show the axis** | Shows or hides the axis. | On or off (default: on) |
| Axis | **Title** | Written under the labels. | Text |
| Axis | **Line colour** | The color of the axis line. | A color (default from the theme) |
| Axis | **Line width** | The thickness of the axis line, in points. | 0.5 to 10 (default: 1) |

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
| Axis | **Line colour** | The color of the axis line. | A color (default from the theme) |
| Axis | **Line width** | The thickness of the axis line, in points. | 0.5 to 10 (default: 1) |

### Heatmap

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Colours | **Lowest value** | The colour of the smallest values. | A color (default from the theme) |
| Colours | **Highest value** | The colour of the largest values; the scale goes smoothly between the two. | A color (default from the theme) |
| Colours | **Colour steps** | Empty is a smooth scale; a number sorts the values into that many bands, each in one colour. | A number, or empty for automatic |
| Range | **Value at the lowest colour** | Empty is 0. | A number, or empty for automatic |
| Range | **Value at the highest colour** | Empty is the largest value. | A number, or empty for automatic |
| Cells | **Text size** | The size of the number written in each cell; a grid with many cells needs it smaller. | 6 to 40 (default: 14) |
| Cells | **Shape** | A circle in each cell as large as its value, like a punch card, or the whole cell. | Whole cell, Circle |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Series

The **Series** part is the parent of the chart's series. Each series is a **Heatmap Series**, listed under it by name.

![The list of parts, with Series open to show its series](images/chart-series-expanded.png)

Select a series to change it. Every series has:

| Setting | What it does |
| --- | --- |
| **Show in the chart** | Leaves the series out without deleting it. |
| **Name (optional)** | What the legend calls the series. |
| **Colour** | The series' color. |

A heatmap has no other settings for a series: how it looks is decided by the parts above.

A series can be split into entries with **Group by**. Each entry has its own colour and label, and can be hidden.

