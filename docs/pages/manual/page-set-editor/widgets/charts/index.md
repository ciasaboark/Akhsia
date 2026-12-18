# Charts

A **Chart** widget draws data as a picture: lines, bars, slices, a dial. It makes a trend, a share or an outlier visible at a
glance, which a table of numbers does not.

A chart is a widget like the others: you place, size and align it as described in [Page widgets](../index.md). This page
describes what all charts have in common. Each [chart type](#the-chart-types) then has a page of its own, with an example and
every one of its parts and settings.

![A page with a bar chart, selected in the page set editor](images/widget-chart-editor.png)

## Adding a chart

1. In the [page set](../../../page-sets/index.md) editor, select **+** above the **Page Components** list and choose **Chart**.
2. Under **Chart type**, choose the kind of chart.
3. Under **Series**, select **+ Add**, and say which data to draw. See [Series and data](series-and-data.md).
4. Drag the handles of the chart to make it larger, and style its parts. See [Styling a chart](styling-a-chart.md).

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

- **Data comes from series.** A chart has no data of its own. It draws its series, and each series reads one query of the report. A chart can have several series, so it can bring together data from several queries. See [Series and data](series-and-data.md).
- **Parts.** Under the chart in the **Page Components** list are its parts: a title, a legend, axes, a grid, labels, and the series. Which parts there are depends on the type. See [Styling a chart](styling-a-chart.md).
- **Settings of the chart itself.** **Chart type**, **Theme**, **Padding**, **Background** and **Border**. Line, area and radar charts also have a **Line width**.
- **Inheritance.** A setting can get its value from the theme, from a part above it, or from you. See [Where a setting's value comes from](styling-a-chart.md#where-a-settings-value-comes-from).
