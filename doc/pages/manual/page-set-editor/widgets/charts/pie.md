# Pie Chart

A pie shows how a whole divides into parts. It works with a few slices, and when the question is each part's share and not the exact numbers. In Akhsia a pie can also be a ring, a half ring, a rose, or several rings one inside the other.

![A pie chart](images/pie-1.png)

*The plain version: a slice for each category, largest first. The slices carry their shares and the legend has the names.*

To add one, choose **Pie Chart** under **Chart type** in the [settings of a chart](index.md#adding-a-chart).

## What it needs from the data

On the **Data** tab of the series window, drag the columns of the query into these boxes:

| Box | Required | What it holds |
| --- | --- | --- |
| **Labels** | Yes | The name of each slice. |
| **Values** | Yes | The numbers to draw. A column that is not a number can only be counted. |

See [Series and data](series-and-data.md) for the other settings on that tab: **Combine rows**, **Filters** and **Advanced filters**.

## More examples

![Example 2: a pie chart](images/pie-2.png)

*A half ring with a hole, which leaves room in a layout. The start and end angles cut it to the upper half.*

![Example 3: a pie chart](images/pie-3.png)

*A rose chart: a slice is as wide as its share, and also reaches as far from the centre as its value, so the biggest ones stand out much more than in a plain pie.*

![Example 4: a pie chart](images/pie-4.png)

*Two series make two rings, one inside the other, from two queries: 2023 in the middle and 2024 around it, each slice named.*

## Good to know

- **Rings.** Each series is a ring, and the series window calls it a **Pie Ring**. With more than one ring, **Gap between rings** sets the space between them.
- **Rose chart.** Switch on **Rose chart** in the **Pie** component to make a slice reach as far as its value, not only as wide.

## The parts of a pie chart

The **Page Components** list shows these parts under the chart. Select one to change its settings. How a setting gets its value is explained in [Styling a chart](styling-a-chart.md#where-a-settings-value-comes-from).

**Title**, **Legend**, **Pie**, **Data Labels** and **Series**.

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

### Pie

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Shape | **Hole in the middle** | Its width in points; 0 is a whole pie. | 0 to 300 (default: 0) |
| Shape | **Outer radius** | Points; empty is as large as fits, and a pie is never larger than that. | A number, or empty for automatic |
| Shape | **Rose chart** | A slice reaches as far as its value, not as wide. | On or off (default: off) |
| Shape | **Rounded corners** | Points; how much the corners of the slices are rounded. | 0 to 30 (default: 0) |
| Angles | **Start angle** | Degrees clockwise from the top. | -360 to 360 (default: 0) |
| Angles | **End angle** | Empty is a full turn; -90 to 90 is the upper half. | A number, or empty for automatic |
| Rings | **Gap between rings** | Points, when there is more than one ring. | 0 to 40 (default: 6) |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Data Labels

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Text | **Size** | The size of the labels, in points. | 6 to 72 (default: 14) |
| Text | **Colour** | The color of the labels. | A color (default from the theme) |
| Text | **Bold** | Whether the labels are bold. | On or off (default: off) |
| Labels | **Show the labels** | Shows or hides the labels on the slices. | On or off (default: on) |
| Labels | **Text** | What each label says. | Name and share, Name, Share, Value, Name and value, Name, value and share, Value, thousands separated, whole, Name and value, thousands separated, whole |
| Labels | **Position** | Rings inside the outer one are always labelled on their slices. | Outside, Inside |
| Labels | **Hide labels on thin slices** | Slices narrower than this many degrees are not labelled. | 0 to 90 (default: 0) |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Series

The **Series** part is the parent of the chart's series. Each series is a **Pie Ring**, listed under it by name.

![The list of parts, with Series open to show its series](images/chart-series-expanded.png)

Select a series to change it. Every series has:

| Setting | What it does |
| --- | --- |
| **Show in the chart** | Leaves the series out without deleting it. |
| **Name (optional)** | What the legend calls the series. |
| **Colour** | The series' color. |

A pie chart has no other settings for a series: how it looks is decided by the parts above.

A series can be split into entries with **Group by**. Each entry has its own colour and label, and can be hidden.

