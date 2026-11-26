# Scatter Chart

A scatter chart plots each row as a point by two numbers, to show whether they are related. Extra columns can add color, size, a trend line, and the distribution of the points.

![A scatter chart](images/scatter-1.png)

*Each point is one of 40 stores, in a color for its region. Bigger stores earn more, and the West earns the most for its size.*

To add one, choose **Scatter Chart** under **Chart type** in the [settings of a chart](index.md#adding-a-chart).

## What it needs from the data

On the **Data** tab of the series window, drag the columns of the query into these boxes:

| Box | Required | What it holds |
| --- | --- | --- |
| **X axis** | Yes | The number that puts each point along the bottom. Numeric. |
| **Y axis** | Yes | The number that puts each point up the side. Numeric. |
| **Size** | No | A number that sets how big each point is, which makes a bubble chart. Numeric. |
| **Group by** | No | Draws a set of points, in a color of its own, for each different value. |

See [Series and data](series-and-data.md) for the other settings on that tab: **Combine rows**, **Filters** and **Advanced filters**.

## More examples

![Example 2: a scatter chart](images/scatter-2.png)

*A third column makes it a bubble chart: the size of a point is the number of staff. Larger stores have more people, so the bubbles grow to the right.*

![Example 3: a scatter chart](images/scatter-3.png)

*Advertising against revenue, all stores together. A logarithmic curve fits best, and its formula is written on it: extra spending buys less and less.*

![Example 4: a scatter chart](images/scatter-4.png)

*Shows where the points are crowded, not only where they are: a small histogram on each side and contour lines of density. Both scales start at zero.*

## Good to know

- Every row is a point, so there is no **Combine rows** setting for a scatter chart.
- The scale along the bottom is a scale of numbers, like the one up the side, so the list of parts has an **X Axis** with the same settings as **Y Axis**.

## The parts of a scatter chart

The **Page Components** list shows these parts under the chart. Select one to change its settings. How a setting gets its value is explained in [Styling a chart](styling-a-chart.md#where-a-settings-value-comes-from).

**Title**, **Legend**, **Axes**, with **X Axis** and **Y Axis** under it, **Scatter**, **Grid** and **Series**.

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

The scale of numbers along the bottom has the same settings as the **Y Axis** below it. Settings that both axes share can be set once on **Axes**, and this axis overrides them with a value of its own.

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

### Scatter

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Points | **Smallest bubble** | Radius in points, when the points have a size. | 1 to 40 (default: 4) |
| Points | **Largest bubble** | Radius in points, when the points have a size. | 2 to 100 (default: 30) |
| Trend line | **Curve through the points** | The curve that fits each set of points best. | None, Straight line, Exponential, Logarithmic, Polynomial |
| Trend line | **Polynomial order** | From 1 to 6. | 1 to 6 (default: 2) |
| Trend line | **Write the formula** | At the end of the curve. | On or off (default: off) |
| Scales | **Start the scales at zero** | Otherwise each scale fits the points. | On or off (default: off) |
| Around the plot | **Histograms** | Of the points, above the plot and to its right. | On or off (default: off) |
| Around the plot | **Density contours** | Lines round where the points are thickest. | On or off (default: off) |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Grid

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Grid | **Show the grid** | Shows or hides the grid lines behind the data. | On or off (default: on) |
| Grid | **Colour** | The color of the grid lines. | A color (default from the theme) |
| Grid | **Line width** | The thickness of the grid lines, in points. | 0.5 to 10 (default: 1) |
| Grid | **Line style** | Whether the grid lines are solid, dashed or dotted. | Solid, Dashed, Dotted |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Series

The **Series** part is the parent of the chart's series. Each series is a **Scatter Series**, listed under it by name.

![The list of parts, with Series open to show its series](images/chart-series-expanded.png)

Select a series to change it. Every series has:

| Setting | What it does |
| --- | --- |
| **Show in the chart** | Leaves the series out without deleting it. |
| **Name (optional)** | What the legend calls the series. |
| **Colour** | The series' color. |

and these settings:

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Markers | **Shape** | The shape of each marker. | Circle, Square, Triangle, Diamond, None |
| Markers | **Size** | The size of each marker. | 1 to 20 (default: 3) |
| Markers | **Fill colour** | The chart's background when not set. | A color (default from the theme) |

**Overrides.** The settings above can be set on **Series**, for every series at once, on a single series, and, when a series uses **Group by**, on each entry of it, such as one region's line. The most specific value wins. The status line says where the value comes from, for example **Set by Series**, or that it **Can be overridden by its entries**. If no value is set at any level, the theme's default is used.

