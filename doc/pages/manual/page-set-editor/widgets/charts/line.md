# Line Chart

A line chart follows a number over a sequence, usually time. Each point is joined to the next, so the eye follows the trend. Use it when the order of the categories matters, such as months, and you want to compare how several lines move together.

![A line chart](images/line-1.png)

*One line for each region. The query adds up the product lines before the chart sees them, so every point is a month of one region.*

To add one, choose **Line Chart** under **Chart type** in the [settings of a chart](index.md#adding-a-chart).

## What it needs from the data

On the **Data** tab of the series window, drag the columns of the query into these boxes:

| Box | Required | What it holds |
| --- | --- | --- |
| **X axis** | Yes | The labels along the bottom, such as the month. |
| **Y axis** | Yes | The numbers to draw. A column that is not a number can only be counted. |
| **Group by** | No | Draws one line for each different value of a field, such as one line for each region. |

See [Series and data](series-and-data.md) for the other settings on that tab: **Combine rows**, **Filters** and **Advanced filters**.

## More examples

![Example 2: a line chart](images/line-2.png)

*Two series from one query. Returns are small next to revenue, so they use the axis on the right, and the highest return month is marked.*

![Example 3: a line chart](images/line-3.png)

*Running revenue as steps: the query writes a running total with a window function, the chart keeps only the two leading regions, and draws steps that hold each value until the next month.*

![Example 4: a line chart](images/line-4.png)

*No SQL filtering: the query returns every row, the chart's own filter keeps the West, and its **Sum** setting adds up the rows of each month. The lines are smoothed.*

## Good to know

- **Two scales.** Draw a series against the **Right** side in the series window and the chart gets a second value axis, listed as **Y Axis (Right)**. It has the same settings as **Y Axis**.
- **Steps and smoothing.** A series can hold each value until the next point (**Steps**) or round the corners between points (**Smooth curve**). See the series settings below.

## The parts of a line chart

The **Page Components** list shows these parts under the chart. Select one to change its settings. How a setting gets its value is explained in [Styling a chart](styling-a-chart.md#where-a-settings-value-comes-from).

**Title**, **Legend**, **Axes**, with **X Axis** and **Y Axis** under it, **Grid**, **Data Labels** and **Series**.

The settings of the chart as a whole, which you see when you select the chart itself, are:

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Look | **Theme** | The colours of the text, lines and background. | Light, Dark, Ant, Vintage, Shine, Walden, Westeros, Chalk, Grafana, Shadcn |
| Look | **Padding** | Space around the chart inside its frame. | 0 to 60 (default: 5) |
| Look | **Line width** | Every line in the chart has this width. | 0.5 to 12 (default: 2) |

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

A series drawn against the **Right** side gets a second value axis, **Y Axis (Right)**, which has the same settings as this one, except that the axis is shown or hidden for both together.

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

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Series

The **Series** part is the parent of the chart's series. Each series is a **Line Series**, listed under it by name.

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
| Line | **Line style** | Whether the line is solid, dashed or dotted. | Solid, Dashed, Dotted, Dash and dot |
| Line | **Smooth curve** | Round the corners between points. | On or off (default: off) |
| Line | **Steps** | Hold each value until the next point. | None, Step at start, Step in middle, Step at end |
| Line | **Fill area** | Colour the area under the line. | On or off (default: off) |
| Markers | **Shape** | The shape of each marker. | Circle, Square, Triangle, Diamond, None |
| Markers | **Size** | The size of each marker. | 1 to 20 (default: 3) |
| Markers | **Fill colour** | The chart's background when not set. | A color (default from the theme) |
| Highlights | **Mark the highest point** | Marks the highest point of the series. | On or off (default: off) |
| Highlights | **Mark the lowest point** | Marks the lowest point of the series. | On or off (default: off) |
| Highlights | **Line at the average** | Draws a line across the chart at the average of the series. | On or off (default: off) |

**Overrides.** The settings above can be set on **Series**, for every series at once, on a single series, and, when a series uses **Group by**, on each entry of it, such as one region's line. The most specific value wins. The status line says where the value comes from, for example **Set by Series**, or that it **Can be overridden by its entries**. If no value is set at any level, the theme's default is used.

