# Funnel Chart

A funnel shows what is left at each stage of a process, so the place where most is lost stands out. It reads a name and an amount for each stage.

![A funnel chart](images/funnel-1.png)

*Counts: how many deals reached each stage. The widest step is the top.*

To add one, choose **Funnel Chart** under **Chart type** in the [settings of a chart](index.md#adding-a-chart).

## What it needs from the data

On the **Data** tab of the series window, drag the columns of the query into these boxes:

| Box | Required | What it holds |
| --- | --- | --- |
| **Stages** | Yes | The name of each stage. |
| **Values** | Yes | How much each stage holds. A column that is not a number can only be counted. |

See [Series and data](series-and-data.md) for the other settings on that tab: **Combine rows**, **Filters** and **Advanced filters**.

## More examples

![Example 2: a funnel chart](images/funnel-2.png)

*The same stages with a different measure: the weighted value of the deals, added up over four quarters. The labels are written inside the stages.*

![Example 3: a funnel chart](images/funnel-3.png)

*Where visitors leave the shop on a phone: nearly nine in ten never reach the cart. The narrowest stage is kept wide enough to hold its label.*

![Example 4: a funnel chart](images/funnel-4.png)

*The same steps on a desktop: much less is lost between the cart and the purchase. Gaps between the stages are wider.*

## Good to know

- **Narrowest end.** A stage is never drawn narrower than this width, so a small one still has room for its label.

## The parts of a funnel chart

The **Page Components** list shows these parts under the chart. Select one to change its settings. How a setting gets its value is explained in [Styling a chart](styling-a-chart.md#where-a-settings-value-comes-from).

**Title**, **Legend**, **Funnel**, **Data Labels** and **Series**.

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

### Funnel

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Stages | **Labels** | Where the name and value of a stage are written. | Right of the stage, Left of the stage, Inside the stage |
| Stages | **Alignment** | Where the stages stand across the width of the chart. | Left, Centre, Right |
| Stages | **Gap between stages** | Points. | 0 to 30 (default: 2) |
| Stages | **Narrowest end** | Points; the least width a stage may have, so a small one can still be seen. | 0 to 200 (default: 20) |
| Stages | **Smallest first** | Otherwise the largest stage is at the top. | On or off (default: off) |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Data Labels

| Group | Setting | What it does | Values |
| --- | --- | --- | --- |
| Text | **Size** | The size of the labels, in points. | 6 to 72 (default: 14) |
| Text | **Colour** | The color of the labels. | A color (default from the theme) |
| Text | **Bold** | Whether the labels are bold. | On or off (default: off) |

Nothing sits below this part of the chart, so its settings have no overrides. A setting that you have not changed uses the theme's default, and its status line reads **Theme default**.

### Series

The **Series** part is the parent of the chart's series. Each series is a **Funnel Series**, listed under it by name.

![The list of parts, with Series open to show its series](images/chart-series-expanded.png)

Select a series to change it. Every series has:

| Setting | What it does |
| --- | --- |
| **Show in the chart** | Leaves the series out without deleting it. |
| **Name (optional)** | What the legend calls the series. |
| **Colour** | The series' color. |

A funnel chart has no other settings for a series: how it looks is decided by the parts above.

A series can be split into entries with **Group by**. Each entry has its own colour and label, and can be hidden.

