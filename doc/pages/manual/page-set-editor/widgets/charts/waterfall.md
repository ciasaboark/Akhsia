# Waterfall Chart

A waterfall shows how a starting number becomes an ending number through a series of increases and decreases. Totals show where the running sum stands.

![A waterfall chart](images/waterfall-1.png)

*A profit and loss statement. The rows flagged as totals, in the third column, show what is left after the steps above them.*

To add one, choose **Waterfall Chart** under **Chart type** in the [settings of a chart](index.md#adding-a-chart).

## What it needs from the data

On the **Data** tab of the series window, drag the columns of the query into these boxes:

| Box | Required | What it holds |
| --- | --- | --- |
| **Categories** | Yes | The labels along the x axis, one for each step. |
| **Values** | Yes | The change at each step. A column that is not a number can only be counted. |
| **Total** | No | A yes or no column. Yes makes the bar a total, which shows the running sum. |

See [Series and data](series-and-data.md) for the other settings on that tab: **Combine rows**, **Filters** and **Advanced filters**.

## More examples

![Example 2: a waterfall chart](images/waterfall-2.png)

*Twelve steps, up and down, and a closing total for the year. The query adds the total as a last row, and the connecting lines are solid.*

![Example 3: a waterfall chart](images/waterfall-3.png)

*A bridge between two years. 2023 is the starting bar, each region adds what it grew by (worked out in the query by subtracting the years), and the last bar is the total, which is 2024.*

## Good to know

- A waterfall has one series, so it has no legend.
- **Colors.** **Increase**, **Decrease** and **Total** each have a color of their own, in the **Bars** component.

## The parts of a waterfall chart

The **Page Components** list shows these parts under the chart. Select one to change its settings. How a setting gets its value is explained in [Styling a chart](styling-a-chart.md#where-a-settings-value-comes-from).

**Title**, **Axes**, with **X Axis** and **Y Axis** under it, **Bars**, **Grid**, **Data Labels** and **Series**.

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

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Labels | **Prefix** | Text put before each label. | Text |
| Labels | **Suffix** | Text put after each label. | Text |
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
| Bars | **Lines between the bars** | How the lines that join one bar to the next are drawn. | Dashed, Solid, None |
| Bars | **Width** | As a share of the room each bar has. | 10 to 100 (default: 60) |
| Colours | **Increase** | The color of a bar that goes up. | A color (default from the theme) |
| Colours | **Decrease** | The color of a bar that goes down. | A color (default from the theme) |
| Colours | **Total** | The color of a total bar. | A color (default from the theme) |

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
| Text | **Size** | The size of the labels, in points. | 6 to 72 (default: 14) |
| Text | **Colour** | The color of the labels. | A color (default from the theme) |
| Text | **Bold** | Whether the labels are bold. | On or off (default: off) |
| Data labels | **Show the value of each bar** | Writes the value on each bar. | On or off (default: on) |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Series

The **Series** part is the parent of the chart's series. Each series is a **Waterfall Series**, listed under it by name.

![The list of parts, with Series open to show its series](images/chart-series-expanded.png)

Select a series to change it. Every series has:

| Setting | What it does |
| --- | --- |
| **Show in the chart** | Leaves the series out without deleting it. |
| **Name (optional)** | What the legend calls the series. |
| **Colour** | The series' color. |

A waterfall chart has no other settings for a series: how it looks is decided by the parts above.

A series can be split into entries with **Group by**. Each entry has its own colour and label, and can be hidden.

