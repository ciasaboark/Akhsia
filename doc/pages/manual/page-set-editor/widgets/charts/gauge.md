# Gauge Chart

A gauge shows one number against a scale, to say whether it is where it should be. The colored segments are the answer: red, amber and green.

![A gauge chart](images/gauge-1.png)

*The average of every reading, on a dial from 0 to 100. Segments start at 0, 60 and 80 and are colored red, amber and green, so the needle shows its state at a glance.*

To add one, choose **Gauge Chart** under **Chart type** in the [settings of a chart](index.md#adding-a-chart).

## What it needs from the data

On the **Data** tab of the series window, drag the columns of the query into these boxes:

| Box | Required | What it holds |
| --- | --- | --- |
| **Value** | Yes | The number the dial shows. The rows are combined into it, and anything but numbers can only be counted. |

See [Series and data](series-and-data.md) for the other settings on that tab: **Combine rows**, **Filters** and **Advanced filters**.

## More examples

![Example 2: a gauge chart](images/gauge-2.png)

*A half dial: it starts on the left and sweeps 180 degrees. A scale from 50 to 100, since anything below 50 is not worth showing, and the number is written with a percent sign.*

![Example 3: a gauge chart](images/gauge-3.png)

*Different measures, each with its own ring, one inside the other. They share a scale, so they must all be percentages to be comparable.*

![Example 4: a gauge chart](images/gauge-4.png)

*The same measure four times, one needle for each region on one dial. The segments are the same as the single dial, so every needle reads against the same thresholds.*

## Good to know

- **Several values.** Each series is a **Gauge Value**. With more than one, they are needles on one dial, or, with **A ring for each value**, rings one inside the other.

## The parts of a gauge chart

The **Page Components** list shows these parts under the chart. Select one to change its settings. How a setting gets its value is explained in [Styling a chart](styling-a-chart.md#where-a-settings-value-comes-from).

**Title**, **Legend**, **Gauge**, **Data Labels** and **Series**.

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

### Gauge

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Scale | **Smallest value** | Empty is 0. | A number, or empty for automatic |
| Scale | **Largest value** | Empty is 100. | A number, or empty for automatic |
| Scale | **Start angle** | Degrees clockwise from the top; 225 is the lower left. | -360 to 360 (default: 225) |
| Scale | **Sweep** | How far round the dial the scale goes, in degrees. | 10 to 360 (default: 270) |
| Scale | **Divisions** | How many parts the scale is divided into. | 1 to 20 (default: 5) |
| Scale | **Show the ends of the scale** | Shows or hides the numbers at the two ends of the scale. | On or off (default: on) |
| Dial | **Arc width** | Points. | 2 to 80 (default: 15) |
| Dial | **Unfilled arc colour** | The color of the part of the arc that the value has not reached. | A color (default from the theme) |
| Dial | **Outer radius** | Points; empty is as large as fits. | A number, or empty for automatic |
| Dial | **Show the pointer** | Shows or hides the needle. | On or off (default: on) |
| Dial | **A ring for each value** | Several values are rings, one inside the other, instead of pointers on one dial. | On or off (default: off) |
| Dial | **Value text** | {c} is the number, as in {c} km/h. | Text |
| Segments | **Segments** | The colored parts of the scale. The first has only a color, and each after it has the number where it starts and a color. | A list of segments, each with a color and the number where it starts |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Data Labels

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Text | **Size** | The size of the labels, in points. | 6 to 72 (default: 14) |
| Text | **Colour** | The color of the labels. | A color (default from the theme) |
| Text | **Bold** | Whether the labels are bold. | On or off (default: off) |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Series

The **Series** part is the parent of the chart's series. Each series is a **Gauge Value**, listed under it by name.

![The list of parts, with Series open to show its series](images/chart-series-expanded.png)

Select a series to change it. Every series has:

| Setting | What it does |
| --- | --- |
| **Show in the chart** | Leaves the series out without deleting it. |
| **Name (optional)** | What the legend calls the series. |
| **Colour** | The series' color. |

A gauge chart has no other settings for a series: how it looks is decided by the parts above.

A series can be split into entries with **Group by**. Each entry has its own colour and label, and can be hidden.

