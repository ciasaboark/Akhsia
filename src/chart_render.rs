//! Draws charts for page widgets.
//!
//! A chart is built with `charts-rs` as an SVG and turned into a PNG by the library's own raster
//! export, at a resolution chosen for where it will be shown: the editor canvas, a preview, or a
//! printed page. The result is an ordinary image, so the page renderer draws it like any other.

use charts_rs::{BarChart, FunnelChart, GaugeChart, HeatmapChart, HistogramChart, HorizontalBarChart, LineChart, PieChart, RadarChart, ScatterChart, TreemapChart, WaterfallChart, svg_to_png_with_size};
use serde_json::{Value, json};

/// How many pixels a chart is drawn with per point of its frame when it is printed or exported.
/// 4.17 pixels per point is about 300 dpi.
pub(crate) const PRINT_PIXELS_PER_POINT: f64 = 300.0 / 72.0;

/// The most pixels a chart image may have along one side, so a very large frame at a high
/// resolution cannot ask for an image that does not fit in memory.
const MAX_PIXELS_PER_SIDE: u32 = 8192;

/// One line of a line chart.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChartSeries {
    /// Name shown in the legend.
    pub(crate) name: String,
    /// One value for each category; `None` is a gap.
    pub(crate) values: Vec<Option<f64>>,
    /// The colour of the line as `#rrggbb`; `None` takes the chart's own palette.
    pub(crate) color: Option<String>,
    /// How the line is drawn, as the library's options for a series: its dashes, marker and so on.
    pub(crate) style: serde_json::Map<String, Value>,
    /// Which value axis the line is drawn against: 0 is the left, 1 the right. It is 1 only in a
    /// chart that has two value axes.
    pub(crate) y_axis_index: usize,
}

/// Which chart on axes is drawn: they share their data and most of their settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AxisKind {
    #[default]
    Line,
    /// Vertical bars.
    Bar,
    /// Horizontal bars.
    HorizontalBar,
    /// Bars that each start where the one before ended; its steps are the first series' values.
    Waterfall,
    /// Shapes on a web with an axis for each category, each reaching as far along an axis as its value.
    Radar,
    /// Bars counting the values of each series' sample that fall in each range; a series' values are the
    /// sample, and there are no categories.
    Histogram,
}

/// How the bars of a bar chart stand together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Stacking {
    #[default]
    SideBySide,
    /// On top of each other.
    Stacked,
    /// On top of each other, each stack as the shares of its whole.
    Shares,
}

/// Everything a chart on axes is drawn from.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct AxisChartInput {
    /// Which chart on axes this is.
    pub(crate) kind: AxisKind,
    /// How bars stand together; a line chart has none.
    pub(crate) stacking: Stacking,
    /// For a waterfall, which of its steps are totals, one for each category.
    pub(crate) totals: Vec<bool>,
    /// The labels along the x axis.
    pub(crate) categories: Vec<String>,
    /// The lines.
    pub(crate) series: Vec<ChartSeries>,
    /// The title; empty draws none.
    pub(crate) title: String,
    /// Text put before and after each label along the x axis.
    pub(crate) x_prefix: String,
    pub(crate) x_suffix: String,
    /// Text put before and after each label along the y axis.
    pub(crate) y_prefix: String,
    pub(crate) y_suffix: String,
    /// Whether the chart has a second value axis, on the right, for the lines whose index is 1.
    pub(crate) two_y_axes: bool,
    /// Text put before and after each label along the right y axis.
    pub(crate) y2_prefix: String,
    pub(crate) y2_suffix: String,
    /// The look the user chose, as the library's options.
    pub(crate) style: crate::chart_style::LibraryStyle,
    /// The colour behind the chart, which the library draws and the markers are filled with; none
    /// leaves the theme's own.
    pub(crate) background: Option<String>,
}

/// What the one value for each name of a round chart is drawn as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RoundKind {
    /// Slices of a circle, in rings.
    #[default]
    Pie,
    /// Bars that narrow with their values.
    Funnel,
    /// Rectangles with the area of their values.
    Treemap,
}

/// One slice of a pie.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PieSlice {
    /// Name shown in the legend and on the slice.
    pub(crate) name: String,
    /// How much of the whole the slice is; never negative.
    pub(crate) value: f64,
    /// The colour of the slice as `#rrggbb`; `None` takes the chart's own palette.
    pub(crate) color: Option<String>,
    /// The ring the slice is in: 0 is the innermost. Slices of one ring share a circle.
    pub(crate) ring: usize,
}

/// Everything a pie chart is drawn from.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PieChartInput {
    /// What the slices are drawn as: a pie, or the stages of a funnel or the tiles of a treemap, which are drawn
    /// from the same data, one value for each name, with one ring.
    pub(crate) kind: RoundKind,
    /// The slices of all rings.
    pub(crate) slices: Vec<PieSlice>,
    /// The title; empty draws none.
    pub(crate) title: String,
    /// The look the user chose, as the library's options.
    pub(crate) style: crate::chart_style::LibraryStyle,
    /// The colour behind the chart; none leaves the theme's own.
    pub(crate) background: Option<String>,
}

/// One number on a dial.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DialValue {
    /// What the number is called.
    pub(crate) name: String,
    /// The number.
    pub(crate) value: f64,
    /// The colour of its pointer or ring as `#rrggbb`; `None` takes the chart's own palette.
    pub(crate) color: Option<String>,
}

/// Everything a gauge is drawn from.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct GaugeChartInput {
    /// The numbers on the dial.
    pub(crate) dials: Vec<DialValue>,
    /// The title; empty draws none.
    pub(crate) title: String,
    /// The look the user chose, as the library's options.
    pub(crate) style: crate::chart_style::LibraryStyle,
    /// The colour behind the chart; none leaves the theme's own.
    pub(crate) background: Option<String>,
}

/// One set of points of a scatter chart.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PointSet {
    /// Name shown in the legend.
    pub(crate) name: String,
    /// The colour of the points as `#rrggbb`; `None` takes the chart's own palette.
    pub(crate) color: Option<String>,
    /// Each point: where it is along the bottom and up the side, and how big it is (for bubbles).
    pub(crate) points: Vec<(f64, f64, Option<f64>)>,
    /// How the points are drawn, as the library's options for a series: their marker.
    pub(crate) style: serde_json::Map<String, Value>,
}

/// Everything a scatter chart is drawn from.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ScatterChartInput {
    /// The sets of points.
    pub(crate) sets: Vec<PointSet>,
    /// Whether the points have a size, which makes them bubbles.
    pub(crate) bubble: bool,
    /// The title; empty draws none.
    pub(crate) title: String,
    /// Text put before and after each label of the scale along the bottom.
    pub(crate) x_prefix: String,
    pub(crate) x_suffix: String,
    /// Text put before and after each label of the scale up the side.
    pub(crate) y_prefix: String,
    pub(crate) y_suffix: String,
    /// The look the user chose, as the library's options.
    pub(crate) style: crate::chart_style::LibraryStyle,
    /// The colour behind the chart; none leaves the theme's own.
    pub(crate) background: Option<String>,
}

/// What a chart is drawn from, whatever its type.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ChartInput {
    Axis(AxisChartInput),
    Pie(PieChartInput),
    Gauge(GaugeChartInput),
    Scatter(ScatterChartInput),
    Heatmap(HeatmapChartInput),
}

/// Everything a heatmap is drawn from: a grid of cells, each with a value or none.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HeatmapChartInput {
    /// The label of each column, left to right.
    pub(crate) x_labels: Vec<String>,
    /// The label of each row; the first is at the bottom.
    pub(crate) y_labels: Vec<String>,
    /// The cells that have a value: where each is (its row times the number of columns, plus its column), and the value.
    pub(crate) cells: Vec<(usize, f64)>,
    /// The title; empty draws none.
    pub(crate) title: String,
    /// The look the user chose, as the library's options.
    pub(crate) style: crate::chart_style::LibraryStyle,
    /// The colour behind the chart; none leaves the theme's own.
    pub(crate) background: Option<String>,
}

/// Returns the options that `charts-rs` reads for a heatmap, as JSON.
fn heatmap_chart_options(input: &HeatmapChartInput, width_points: f64, height_points: f64) -> Value {
    let data: Vec<Value> = input.cells.iter().map(|(index, value)| json!([index, value])).collect();
    let mut series = json!({ "data": data });
    // The scale and the shape of a cell, as the user chose them, go in with the cells.
    if let Some(chosen) = input.style.specific.get("series").and_then(Value::as_object) {
        for (key, value) in chosen {
            series[key] = value.clone();
        }
    }
    let mut options = json!({ "width": width_points, "height": height_points, "x_axis_data": input.x_labels, "y_axis_data": input.y_labels, "series": series });
    if !input.title.is_empty() {
        options["title_text"] = json!(input.title);
    }
    for (key, value) in input.style.chart.iter() {
        options[key] = value.clone();
    }
    let mut y_axis = input.style.y_axis.clone();
    if !y_axis.is_empty() {
        options["y_axis_configs"] = json!([Value::Object(std::mem::take(&mut y_axis))]);
    }
    options
}

/// Draws a heatmap for a frame of the given size in points, as PNG bytes.
fn render_heatmap_chart_png(input: &HeatmapChartInput, width_points: f64, height_points: f64, pixels_per_point: f64) -> Result<Vec<u8>, ChartRenderError> {
    let options = heatmap_chart_options(input, width_points, height_points);
    let mut chart = HeatmapChart::from_json(&options.to_string())
        .map_err(|error| ChartRenderError { message: format!("the chart options were not accepted: {error}") })?;
    if let Some(color) = input.background.as_deref().and_then(charts_rs::Color::parse) {
        chart.base.background_color = color;
    }
    let svg = chart.svg().map_err(|error| ChartRenderError { message: format!("the chart could not be drawn: {error}") })?;
    let (width, height) = pixel_size(width_points, height_points, pixels_per_point);
    svg_to_png_with_size(&svg, Some(width), Some(height))
        .map_err(|error| ChartRenderError { message: format!("the chart could not be turned into an image: {error}") })
}

/// Returns a heatmap to look at in tests: weekdays by hours.
#[cfg(test)]
pub(crate) fn sample_heatmap_chart() -> HeatmapChartInput {
    let hours = ["9", "12", "15", "18"].map(String::from).to_vec();
    let days = ["Mon", "Tue", "Wed", "Thu", "Fri"].map(String::from).to_vec();
    let cells = (0..days.len() * hours.len()).map(|index| (index, 5.0 + ((index * 7) % 11) as f64 * 3.0)).collect();
    HeatmapChartInput { x_labels: hours, y_labels: days, cells, title: "Orders".to_string(), ..Default::default() }
}

/// The radius of the markers of a scatter chart when the settings do not say, which is what they show.
const DEFAULT_MARKER_SIZE: f64 = 3.0;

/// Returns the options that `charts-rs` reads for a scatter chart, as JSON.
fn scatter_chart_options(input: &ScatterChartInput, width_points: f64, height_points: f64) -> Value {
    let series: Vec<Value> = input
        .sets
        .iter()
        .map(|set| {
            // The points are the library's flat list: x, y and, for bubbles, size, one point after another.
            let data: Vec<f64> = set.points.iter().flat_map(|(x, y, size)| [Some(*x), Some(*y), input.bubble.then(|| size.unwrap_or(1.0))]).flatten().collect();
            json!({ "name": set.name, "data": data })
        })
        .collect();
    let mut options = json!({ "width": width_points, "height": height_points, "series_list": series });
    // The library takes the markers of a scatter chart as lists, one for each set, and not as an option of
    // the set. A set with none of its own has a circle, as the settings say, where the library would give
    // its sets a different shape each and a larger size.
    let symbols: Vec<Value> = input.sets.iter().map(|set| set.style.get("symbol").cloned().unwrap_or_else(|| json!({ "type": "circle" }))).collect();
    let sizes: Vec<f64> = input.sets.iter().map(|set| set.style.get("symbol").and_then(|symbol| symbol["size"].as_f64()).unwrap_or(DEFAULT_MARKER_SIZE)).collect();
    options["series_symbols"] = json!(symbols);
    options["series_symbol_sizes"] = json!(sizes);
    if input.sets.iter().any(|set| set.color.is_some()) {
        options["series_colors"] = json!(input.sets.iter().map(|set| set.color.clone()).collect::<Vec<_>>());
    }
    if input.bubble {
        options["bubble"] = json!(true);
    }
    if !input.title.is_empty() {
        options["title_text"] = json!(input.title);
    }
    for (key, value) in input.style.chart.iter().chain(input.style.specific.iter()) {
        options[key] = value.clone();
    }
    let mut x_axis = input.style.x_value_axis.clone();
    if !input.x_prefix.is_empty() || !input.x_suffix.is_empty() {
        x_axis.insert("axis_formatter".to_string(), json!(label_pattern(&input.x_prefix, &input.x_suffix)));
    }
    if !x_axis.is_empty() {
        options["x_axis_config"] = Value::Object(x_axis);
    }
    let mut y_axis = input.style.y_axis.clone();
    if !input.y_prefix.is_empty() || !input.y_suffix.is_empty() {
        y_axis.insert("axis_formatter".to_string(), json!(label_pattern(&input.y_prefix, &input.y_suffix)));
    }
    if !y_axis.is_empty() {
        options["y_axis_configs"] = json!([Value::Object(y_axis)]);
    }
    options
}

/// Draws a scatter chart for a frame of the given size in points, as PNG bytes.
fn render_scatter_chart_png(input: &ScatterChartInput, width_points: f64, height_points: f64, pixels_per_point: f64) -> Result<Vec<u8>, ChartRenderError> {
    let options = scatter_chart_options(input, width_points, height_points);
    let mut chart = ScatterChart::from_json(&options.to_string())
        .map_err(|error| ChartRenderError { message: format!("the chart options were not accepted: {error}") })?;
    if let Some(color) = input.background.as_deref().and_then(charts_rs::Color::parse) {
        chart.base.background_color = color;
    }
    let svg = chart
        .svg()
        .map_err(|error| ChartRenderError { message: format!("the chart could not be drawn: {error}") })?;
    let (width, height) = pixel_size(width_points, height_points, pixels_per_point);
    svg_to_png_with_size(&svg, Some(width), Some(height))
        .map_err(|error| ChartRenderError { message: format!("the chart could not be turned into an image: {error}") })
}

/// Returns the options that `charts-rs` reads for a gauge, as JSON.
fn gauge_chart_options(input: &GaugeChartInput, width_points: f64, height_points: f64) -> Value {
    let series: Vec<Value> = input.dials.iter().map(|dial| json!({ "name": dial.name, "data": [dial.value] })).collect();
    let mut options = json!({ "width": width_points, "height": height_points, "series_list": series });
    if input.dials.iter().any(|dial| dial.color.is_some()) {
        options["series_colors"] = json!(input.dials.iter().map(|dial| dial.color.clone()).collect::<Vec<_>>());
    }
    if !input.title.is_empty() {
        options["title_text"] = json!(input.title);
    }
    for (key, value) in input.style.chart.iter().chain(input.style.specific.iter()) {
        options[key] = value.clone();
    }
    options
}

/// Draws a gauge for a frame of the given size in points, as PNG bytes.
fn render_gauge_chart_png(input: &GaugeChartInput, width_points: f64, height_points: f64, pixels_per_point: f64) -> Result<Vec<u8>, ChartRenderError> {
    let options = gauge_chart_options(input, width_points, height_points);
    let mut chart = GaugeChart::from_json(&options.to_string())
        .map_err(|error| ChartRenderError { message: format!("the chart options were not accepted: {error}") })?;
    if let Some(color) = input.background.as_deref().and_then(charts_rs::Color::parse) {
        chart.base.background_color = color;
    }
    let svg = chart
        .svg()
        .map_err(|error| ChartRenderError { message: format!("the chart could not be drawn: {error}") })?;
    let (width, height) = pixel_size(width_points, height_points, pixels_per_point);
    svg_to_png_with_size(&svg, Some(width), Some(height))
        .map_err(|error| ChartRenderError { message: format!("the chart could not be turned into an image: {error}") })
}

/// Returns the options that `charts-rs` reads for a pie chart, as JSON.
fn pie_chart_options(input: &PieChartInput, width_points: f64, height_points: f64) -> Value {
    let series: Vec<Value> = input
        .slices
        .iter()
        .map(|slice| json!({ "name": slice.name, "data": [slice.value], "ring": slice.ring }))
        .collect();
    let mut options = json!({
        "width": width_points,
        "height": height_points,
        "series_list": series,
        // A pie is shown with its legend like any other chart, unless the user turns it off.
        "legend_show": true,
    });
    if input.slices.iter().any(|slice| slice.color.is_some()) {
        options["series_colors"] = json!(input.slices.iter().map(|slice| slice.color.clone()).collect::<Vec<_>>());
    }
    if !input.title.is_empty() {
        options["title_text"] = json!(input.title);
    }
    for (key, value) in &input.style.chart {
        options[key] = value.clone();
    }
    // What the pie is asked for when nothing is set, then what the user chose.
    for (key, value) in crate::chart_style::pie_defaults().iter().chain(input.style.specific.iter()) {
        options[key] = value.clone();
    }
    options
}

/// Returns the options that `charts-rs` reads for a funnel or a treemap, as JSON: a stage or a tile is a series of
/// one value.
fn funnel_chart_options(input: &PieChartInput, width_points: f64, height_points: f64) -> Value {
    let series: Vec<Value> = input.slices.iter().map(|slice| json!({ "name": slice.name, "data": [slice.value] })).collect();
    let mut options = json!({ "width": width_points, "height": height_points, "series_list": series, "legend_show": true });
    if input.slices.iter().any(|slice| slice.color.is_some()) {
        options["series_colors"] = json!(input.slices.iter().map(|slice| slice.color.clone()).collect::<Vec<_>>());
    }
    if !input.title.is_empty() {
        options["title_text"] = json!(input.title);
    }
    for (key, value) in input.style.chart.iter().chain(input.style.specific.iter()) {
        options[key] = value.clone();
    }
    options
}

/// Draws a pie chart, or a funnel, for a frame of the given size in points, as PNG bytes.
fn render_pie_chart_png(input: &PieChartInput, width_points: f64, height_points: f64, pixels_per_point: f64) -> Result<Vec<u8>, ChartRenderError> {
    fn rejected(error: impl std::fmt::Display) -> ChartRenderError {
        ChartRenderError { message: format!("the chart options were not accepted: {error}") }
    }
    let background = input.background.as_deref().and_then(charts_rs::Color::parse);
    let svg = if input.kind == RoundKind::Funnel {
        let options = funnel_chart_options(input, width_points, height_points);
        let mut chart = FunnelChart::from_json(&options.to_string()).map_err(rejected)?;
        if let Some(color) = background {
            chart.base.background_color = color;
        }
        chart.svg()
    } else if input.kind == RoundKind::Treemap {
        let options = funnel_chart_options(input, width_points, height_points);
        let mut chart = TreemapChart::from_json(&options.to_string()).map_err(rejected)?;
        if let Some(color) = background {
            chart.base.background_color = color;
        }
        chart.svg()
    } else {
        let options = pie_chart_options(input, width_points, height_points);
        let mut chart = PieChart::from_json(&options.to_string()).map_err(rejected)?;
        if let Some(color) = background {
            chart.base.background_color = color;
        }
        chart.svg()
    }
    .map_err(|error| ChartRenderError { message: format!("the chart could not be drawn: {error}") })?;
    let (width, height) = pixel_size(width_points, height_points, pixels_per_point);
    svg_to_png_with_size(&svg, Some(width), Some(height))
        .map_err(|error| ChartRenderError { message: format!("the chart could not be turned into an image: {error}") })
}

/// Draws a chart of any type for a frame of the given size in points, as PNG bytes of
/// `pixels_per_point` pixels for each point.
pub(crate) fn render_chart_png(input: &ChartInput, width_points: f64, height_points: f64, pixels_per_point: f64) -> Result<Vec<u8>, ChartRenderError> {
    if !(width_points > 0.0 && height_points > 0.0) {
        return Err(ChartRenderError { message: "a chart needs a frame with a width and a height".to_string() });
    }
    match input {
        ChartInput::Axis(line) => render_axis_chart_png(line, width_points, height_points, pixels_per_point),
        ChartInput::Pie(pie) => render_pie_chart_png(pie, width_points, height_points, pixels_per_point),
        ChartInput::Gauge(gauge) => render_gauge_chart_png(gauge, width_points, height_points, pixels_per_point),
        ChartInput::Scatter(scatter) => render_scatter_chart_png(scatter, width_points, height_points, pixels_per_point),
        ChartInput::Heatmap(heatmap) => render_heatmap_chart_png(heatmap, width_points, height_points, pixels_per_point),
    }
}

/// Makes the label pattern the library reads from the text around a label. The library replaces
/// `{c}` with the label, and anything else with itself, so braces in the text are left out.
fn label_pattern(prefix: &str, suffix: &str) -> String {
    let plain = |text: &str| text.replace(['{', '}'], "");
    format!("{}{{c}}{}", plain(prefix), plain(suffix))
}

/// A chart that could not be drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChartRenderError {
    /// What went wrong, in words fit for a log.
    pub(crate) message: String,
}

impl std::fmt::Display for ChartRenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ChartRenderError {}

/// Returns a waterfall to look at in tests: a start, a rise, a fall and a total.
#[cfg(test)]
pub(crate) fn sample_waterfall_chart() -> AxisChartInput {
    AxisChartInput {
        kind: AxisKind::Waterfall,
        categories: ["Start", "Sales", "Costs", "Refunds", "Profit"].map(String::from).to_vec(),
        series: vec![ChartSeries {
            name: "Profit".to_string(),
            values: [100.0, 60.0, -45.0, -15.0, 0.0].map(Some).to_vec(),
            color: None,
            style: Default::default(),
            y_axis_index: 0,
        }],
        totals: vec![false, false, false, false, true],
        ..Default::default()
    }
}

/// Returns a scatter chart to look at in tests: two sets of points, some with a size.
#[cfg(test)]
pub(crate) fn sample_scatter_chart() -> ScatterChartInput {
    let set = |name: &str, color: &str, points: &[(f64, f64, f64)]| PointSet {
        name: name.to_string(),
        color: Some(color.to_string()),
        points: points.iter().map(|(x, y, size)| (*x, *y, Some(*size))).collect(),
        style: Default::default(),
    };
    ScatterChartInput {
        sets: vec![
            set("Blue", "#4c78a8", &[(150.0, 52.0, 8.0), (156.0, 55.0, 14.0), (160.0, 58.0, 20.0), (163.0, 60.0, 9.0), (165.0, 63.0, 12.0), (170.0, 67.0, 18.0), (172.0, 70.0, 30.0), (176.0, 72.0, 11.0), (180.0, 78.0, 16.0), (186.0, 85.0, 24.0)]),
            set("Red", "#e45756", &[(155.0, 60.0, 14.0), (159.0, 64.0, 10.0), (163.0, 68.0, 9.0), (167.0, 73.0, 15.0), (170.0, 77.0, 22.0), (174.0, 80.0, 13.0), (178.0, 88.0, 11.0), (181.0, 91.0, 19.0), (184.0, 96.0, 18.0)]),
        ],
        title: "Height and weight".to_string(),
        ..Default::default()
    }
}

/// Returns a gauge to look at in tests: two values on one dial.
#[cfg(test)]
pub(crate) fn sample_gauge_chart() -> GaugeChartInput {
    let dial = |name: &str, value: f64| DialValue { name: name.to_string(), value, color: None };
    GaugeChartInput { dials: vec![dial("Load", 72.0), dial("Memory", 41.0)], title: "Servers".to_string(), ..Default::default() }
}

/// Returns a treemap to look at in tests: five tiles.
#[cfg(test)]
pub(crate) fn sample_treemap_chart() -> PieChartInput {
    let tile = |name: &str, value: f64| PieSlice { name: name.to_string(), value, color: None, ring: 0 };
    PieChartInput {
        kind: RoundKind::Treemap,
        slices: vec![tile("Hardware", 420.0), tile("Software", 310.0), tile("Services", 180.0), tile("Training", 90.0), tile("Other", 40.0)],
        title: "Revenue".to_string(),
        ..Default::default()
    }
}

/// Returns a funnel to look at in tests: four stages.
#[cfg(test)]
pub(crate) fn sample_funnel_chart() -> PieChartInput {
    let stage = |name: &str, value: f64| PieSlice { name: name.to_string(), value, color: None, ring: 0 };
    PieChartInput {
        kind: RoundKind::Funnel,
        slices: vec![stage("Visits", 1000.0), stage("Sign-ups", 620.0), stage("Trials", 340.0), stage("Paid", 120.0)],
        title: "Conversion".to_string(),
        ..Default::default()
    }
}

/// Returns a histogram to look at in tests: two samples of numbers.
#[cfg(test)]
pub(crate) fn sample_histogram_chart() -> AxisChartInput {
    let sample = |name: &str, centre: f64| ChartSeries {
        name: name.to_string(),
        values: (0..60).map(|index| Some(centre + (f64::from(index) * 7.3).sin() * 12.0 + f64::from(index % 5))).collect(),
        color: None,
        style: Default::default(),
        y_axis_index: 0,
    };
    AxisChartInput { kind: AxisKind::Histogram, series: vec![sample("North", 50.0), sample("South", 62.0)], title: "Order sizes".to_string(), ..Default::default() }
}

/// Returns the data a chart shows before it has columns of its own, so a new chart is something to
/// look at, and so a template (which has no query) has a chart to place.
#[cfg(test)]
pub(crate) fn sample_axis_chart() -> AxisChartInput {
    AxisChartInput {
        categories: ["Jan", "Feb", "Mar", "Apr", "May", "Jun"].map(String::from).to_vec(),
        series: vec![
            ChartSeries { name: "Series 1".to_string(), values: [120.0, 132.0, 101.0, 134.0, 90.0, 140.0].map(Some).to_vec(), color: None, style: Default::default(), y_axis_index: 0 },
            ChartSeries { name: "Series 2".to_string(), values: [220.0, 182.0, 191.0, 234.0, 190.0, 260.0].map(Some).to_vec(), color: None, style: Default::default(), y_axis_index: 0 },
        ],
        ..Default::default()
    }
}

/// Returns the options that `charts-rs` reads for a line chart, as JSON text. The size is that of
/// the frame in points: the library lays the chart out in those units, and the image it makes is
/// then scaled to the pixel size that was asked for.
fn axis_chart_options(input: &AxisChartInput, width_points: f64, height_points: f64) -> Value {
    let series: Vec<Value> = input
        .series
        .iter()
        .map(|series| {
            let mut line = json!({ "name": series.name, "data": series.values });
            // Bars with the same stack name are put on top of each other, on each value axis.
            if input.stacking != Stacking::SideBySide {
                line["stack"] = json!("stack");
            }
            if series.y_axis_index != 0 {
                line["y_axis_index"] = json!(series.y_axis_index);
            }
            for (key, value) in &series.style {
                line[key] = value.clone();
            }
            if input.style.data_labels {
                line["label_show"] = json!(true);
            }
            line
        })
        .collect();
    let mut options = json!({
        "width": width_points,
        "height": height_points,
        "x_axis_data": input.categories,
        "series_list": series,
    });
    if input.series.iter().any(|series| series.color.is_some()) {
        options["series_colors"] = json!(input.series.iter().map(|series| series.color.clone()).collect::<Vec<_>>());
    }
    if !input.title.is_empty() {
        options["title_text"] = json!(input.title);
    }
    if input.stacking == Stacking::Shares {
        options["stack_percent"] = json!(true);
    }
    if input.kind == AxisKind::Radar {
        // The categories are the axes of the web; how far each reaches is worked out from the data.
        options["indicators"] = json!(input.categories.iter().map(|name| json!({ "name": name })).collect::<Vec<_>>());
    }
    if input.kind == AxisKind::Waterfall {
        // A waterfall is drawn from its steps: a value, and whether the bar is a total.
        let values = input.series.first().map(|series| series.values.as_slice()).unwrap_or_default();
        let steps: Vec<Value> = values
            .iter()
            .enumerate()
            .map(|(index, value)| json!([value.unwrap_or(0.0), input.totals.get(index).copied().unwrap_or(false)]))
            .collect();
        options["data"] = json!(steps);
        if let Some(object) = options.as_object_mut() {
            object.remove("series_list");
        }
    }
    // What the user chose comes after what the data gives, so it wins.
    for (key, value) in input.style.chart.iter().chain(input.style.specific.iter()) {
        options[key] = value.clone();
    }
    if !input.x_prefix.is_empty() || !input.x_suffix.is_empty() {
        options["x_axis_formatter"] = json!(label_pattern(&input.x_prefix, &input.x_suffix));
    }
    let mut y_axis = input.style.y_axis.clone();
    if !input.y_prefix.is_empty() || !input.y_suffix.is_empty() {
        y_axis.insert("axis_formatter".to_string(), json!(label_pattern(&input.y_prefix, &input.y_suffix)));
    }
    if input.two_y_axes {
        let mut right = input.style.y_axis_right.clone();
        if !input.y2_prefix.is_empty() || !input.y2_suffix.is_empty() {
            right.insert("axis_formatter".to_string(), json!(label_pattern(&input.y2_prefix, &input.y2_suffix)));
        }
        options["y_axis_configs"] = json!([Value::Object(y_axis), Value::Object(right)]);
    } else if !y_axis.is_empty() {
        options["y_axis_configs"] = json!([Value::Object(y_axis)]);
    }
    options
}

/// Returns the size in pixels of the image for a frame, never below one pixel and never above the
/// largest side allowed.
fn pixel_size(width_points: f64, height_points: f64, pixels_per_point: f64) -> (u32, u32) {
    let side = |points: f64| ((points * pixels_per_point).round().max(1.0) as u32).min(MAX_PIXELS_PER_SIDE);
    (side(width_points), side(height_points))
}

/// Draws a chart on axes for a frame of the given size in points, as PNG bytes of
/// `pixels_per_point` pixels for each point.
pub(crate) fn render_axis_chart_png(
    input: &AxisChartInput,
    width_points: f64,
    height_points: f64,
    pixels_per_point: f64,
) -> Result<Vec<u8>, ChartRenderError> {
    if !(width_points > 0.0 && height_points > 0.0) {
        return Err(ChartRenderError { message: "a chart needs a frame with a width and a height".to_string() });
    }
    let options = axis_chart_options(input, width_points, height_points).to_string();
    fn rejected(error: impl std::fmt::Display) -> ChartRenderError {
        ChartRenderError { message: format!("the chart options were not accepted: {error}") }
    }
    let background = input.background.as_deref().and_then(charts_rs::Color::parse);
    // The charts on axes are different types of the library, which share what they draw from.
    let svg = match input.kind {
        AxisKind::Line => {
            let mut chart = LineChart::from_json(&options).map_err(rejected)?;
            if let Some(color) = background {
                chart.base.background_color = color;
            }
            chart.svg()
        }
        AxisKind::Bar => {
            let mut chart = BarChart::from_json(&options).map_err(rejected)?;
            if let Some(color) = background {
                chart.base.background_color = color;
            }
            chart.svg()
        }
        AxisKind::HorizontalBar => {
            let mut chart = HorizontalBarChart::from_json(&options).map_err(rejected)?;
            if let Some(color) = background {
                chart.base.background_color = color;
            }
            chart.svg()
        }
        AxisKind::Radar => {
            let mut chart = RadarChart::from_json(&options).map_err(rejected)?;
            if let Some(color) = background {
                chart.base.background_color = color;
            }
            chart.svg()
        }
        AxisKind::Histogram => {
            let mut chart = HistogramChart::from_json(&options).map_err(rejected)?;
            if let Some(color) = background {
                chart.base.background_color = color;
            }
            chart.svg()
        }
        AxisKind::Waterfall => {
            let mut chart = WaterfallChart::from_json(&options).map_err(rejected)?;
            if let Some(color) = background {
                chart.base.background_color = color;
            }
            chart.svg()
        }
    }
    .map_err(|error| ChartRenderError { message: format!("the chart could not be drawn: {error}") })?;
    let (width, height) = pixel_size(width_points, height_points, pixels_per_point);
    svg_to_png_with_size(&svg, Some(width), Some(height))
        .map_err(|error| ChartRenderError { message: format!("the chart could not be turned into an image: {error}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> AxisChartInput {
        AxisChartInput {
            categories: ["Mon", "Tue", "Wed", "Thu", "Fri"].map(String::from).to_vec(),
            series: vec![
                ChartSeries { name: "Email".to_string(), values: vec![Some(120.0), Some(132.0), None, Some(134.0), Some(90.0)], color: Some("#c0392b".to_string()), style: Default::default(), y_axis_index: 0 },
                ChartSeries { name: "Search".to_string(), values: vec![Some(220.0), Some(182.0), Some(191.0), Some(234.0), Some(290.0)], color: None, style: Default::default(), y_axis_index: 0 },
            ],
            title: "Visits".to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn lines_on_the_right_axis_get_a_second_axis_config_and_the_others_stay_as_they_were() {
        let mut input = sample();
        input.two_y_axes = true;
        input.series[1].y_axis_index = 1;
        input.style.y_axis.insert("axis_font_size".to_string(), json!(20));
        input.style.y_axis_right.insert("axis_font_size".to_string(), json!(9));
        input.y2_suffix = " %".to_string();
        let options = axis_chart_options(&input, 360.0, 216.0);
        assert!(options["series_list"][0].get("y_axis_index").is_none());
        assert_eq!(options["series_list"][1]["y_axis_index"], 1);
        assert_eq!(options["y_axis_configs"][0]["axis_font_size"], 20);
        assert_eq!(options["y_axis_configs"][1]["axis_font_size"], 9);
        assert_eq!(options["y_axis_configs"][1]["axis_formatter"], "{c} %");
        // The library draws it, with a label of the right axis on the right of the chart.
        let png = render_axis_chart_png(&input, 360.0, 216.0, 1.0).unwrap();
        assert!(!png.is_empty());
        // With one axis there is one config, and the second one's options are not sent.
        input.two_y_axes = false;
        input.series[1].y_axis_index = 0;
        let options = axis_chart_options(&input, 360.0, 216.0);
        assert_eq!(options["y_axis_configs"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_line_chart_becomes_a_png_of_the_size_asked_for() {
        let png = render_axis_chart_png(&sample(), 360.0, 216.0, 2.0).expect("the chart draws");
        let image = image::load_from_memory_with_format(&png, image::ImageFormat::Png).expect("a PNG comes back");
        assert_eq!((image.width(), image.height()), (720, 432));
    }

    #[test]
    fn the_chart_is_not_blank() {
        let png = render_axis_chart_png(&sample(), 360.0, 216.0, 1.0).unwrap();
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        let first = *image.get_pixel(0, 0);
        assert!(image.pixels().any(|pixel| *pixel != first), "a drawn chart has more than one colour");
    }

    #[test]
    fn the_text_around_the_labels_reaches_the_library_without_braces() {
        let mut input = sample();
        input.y_prefix = "$".to_string();
        input.y_suffix = " {k}".to_string();
        input.x_suffix = "!".to_string();
        let options = axis_chart_options(&input, 360.0, 216.0);
        assert_eq!(options["y_axis_configs"][0]["axis_formatter"], "${c} k");
        assert_eq!(options["x_axis_formatter"], "{c}!");
        assert!(axis_chart_options(&sample(), 360.0, 216.0).get("y_axis_configs").is_none(), "nothing is sent when there is no text");
        // The library accepts them and draws.
        assert!(render_axis_chart_png(&input, 360.0, 216.0, 1.0).is_ok());
    }

    fn pie_sample() -> PieChartInput {
        let slice = |name: &str, value: f64, ring: usize| PieSlice { name: name.to_string(), value, color: None, ring };
        PieChartInput {
            slices: vec![slice("North", 40.0, 0), slice("South", 25.0, 0), slice("East", 35.0, 0)],
            title: "Sales".to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn a_pie_is_a_whole_flat_pie_unless_the_user_chose_otherwise() {
        let input = pie_sample();
        let options = pie_chart_options(&input, 360.0, 216.0);
        // The library's own defaults are a donut that reaches out by its values.
        assert_eq!(options["rose_type"], false);
        assert_eq!(options["inner_radius"], 0);
        assert_eq!(options["legend_show"], true);
        assert_eq!(options["series_list"][1], json!({ "name": "South", "data": [25.0], "ring": 0 }));
        // What the user chose wins, apart from the radius, which is always as large as fits.
        let mut chosen = pie_sample();
        chosen.style.specific.insert("inner_radius".to_string(), json!(60));
        chosen.style.specific.insert("rose_type".to_string(), json!(true));
        chosen.style.specific.insert("radius".to_string(), json!(80));
        chosen.style.chart.insert("legend_show".to_string(), json!(false));
        let options = pie_chart_options(&chosen, 360.0, 216.0);
        assert_eq!((&options["inner_radius"], &options["rose_type"], &options["legend_show"]), (&json!(60), &json!(true), &json!(false)));
        assert_eq!(options["radius"], 80, "an outer radius that was set is asked for");
        assert_eq!(pie_chart_options(&pie_sample(), 360.0, 216.0)["radius"], 5000, "with none, as large as fits");
    }

    #[test]
    fn a_pie_draws_with_rings_and_colours_and_a_frame_without_size_is_refused() {
        let mut input = pie_sample();
        input.slices.push(PieSlice { name: "Inner".to_string(), value: 10.0, color: Some("#2874a6".to_string()), ring: 1 });
        for slice in &mut input.slices {
            slice.color.get_or_insert_with(|| "#c0392b".to_string());
        }
        let png = render_chart_png(&ChartInput::Pie(input), 360.0, 216.0, 1.0).unwrap();
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        let first = *image.pixels().next().unwrap();
        assert!(image.pixels().any(|pixel| *pixel != first), "a drawn pie has more than one colour");
        assert!(render_chart_png(&ChartInput::Pie(pie_sample()), 0.0, 100.0, 1.0).is_err());
    }

    /// How many pixels of an image are exactly one colour.
    fn pixels_of(png: &[u8], rgb: [u8; 3]) -> usize {
        image::load_from_memory(png).unwrap().to_rgba8().pixels().filter(|pixel| pixel.0[..3] == rgb).count()
    }

    #[test]
    fn a_slice_or_a_line_with_no_text_is_still_drawn_and_only_its_legend_entry_is_left_out() {
        // A pie: the slice is as big whether or not it has a name.
        let mut named = pie_sample();
        for (slice, color) in named.slices.iter_mut().zip(["#c0392b", "#2874a6", "#239b56"]) {
            slice.color = Some(color.to_string());
        }
        let mut blank = named.clone();
        blank.slices[1].name.clear();
        let picture = |input: &PieChartInput| render_chart_png(&ChartInput::Pie(input.clone()), 360.0, 216.0, 1.0).unwrap();
        let (with_name, without_name) = (pixels_of(&picture(&named), [0x28, 0x74, 0xa6]), pixels_of(&picture(&blank), [0x28, 0x74, 0xa6]));
        assert!(with_name > 500, "the slice is drawn ({with_name} pixels)");
        // The legend marker and the label are gone, which is a few hundred pixels at most; the slice is not.
        assert!(without_name * 100 >= with_name * 85 && without_name > 500, "{with_name} pixels with its name, {without_name} without");
        // A line: the same.
        let mut lines = sample();
        lines.series[1].color = Some("#2874a6".to_string());
        let mut unnamed = lines.clone();
        unnamed.series[1].name.clear();
        let draw = |input: &AxisChartInput| render_axis_chart_png(input, 360.0, 216.0, 1.0).unwrap();
        let (with_name, without_name) = (pixels_of(&draw(&lines), [0x28, 0x74, 0xa6]), pixels_of(&draw(&unnamed), [0x28, 0x74, 0xa6]));
        assert!(with_name > 100 && without_name * 100 >= with_name * 70, "{with_name} pixels with its name, {without_name} without");
        assert!(without_name < with_name, "the legend entry's marker is gone");
    }

    #[test]
    fn a_gauge_is_drawn_from_its_values_and_its_dial_settings_change_the_picture() {
        let draw = |input: &GaugeChartInput| render_chart_png(&ChartInput::Gauge(input.clone()), 360.0, 240.0, 1.0).expect("the library accepts it");
        let plain = sample_gauge_chart();
        let options = gauge_chart_options(&plain, 360.0, 240.0);
        assert_eq!(options["series_list"], json!([{ "name": "Load", "data": [72.0] }, { "name": "Memory", "data": [41.0] }]));
        assert_eq!(options["title_text"], "Servers");
        let base = draw(&plain);
        let with = |pairs: &[(&str, Value)]| {
            let mut input = plain.clone();
            for (key, value) in pairs {
                input.style.specific.insert(key.to_string(), value.clone());
            }
            draw(&input)
        };
        for (key, value) in [
            ("min", json!(-50)),
            ("max", json!(200)),
            ("start_angle", json!(180)),
            ("sweep_angle", json!(180)),
            ("arc_width", json!(30)),
            ("show_pointer", json!(false)),
            ("show_axis_label", json!(false)),
            ("split_number", json!(10)),
            ("value_formatter", json!("{c} MB")),
            ("multi_ring", json!(true)),
            ("thresholds", json!([30, 60])),
        ] {
            assert!(with(&[(key, value.clone())]) != base, "{key} = {value} changes the dial");
        }
        // With segments, the arc has a colour for each.
        let segments = with(&[("thresholds", json!([30, 60]))]);
        assert!(with(&[("thresholds", json!([30, 60])), ("colors", json!(["#00aa00", "#ffaa00", "#cc0000"]))]) != segments);
    }

    #[test]
    fn writes_a_sample_gauge_for_inspection() {
        if let Ok(path) = std::env::var("AKHSIA_GAUGE_PNG") {
            let mut input = sample_gauge_chart();
            if std::env::var("AKHSIA_GAUGE_SEGMENTS").is_ok() {
                input.dials.truncate(1);
                input.style.specific.insert("thresholds".to_string(), json!([40, 70]));
                input.style.specific.insert("colors".to_string(), json!(["#54a24b", "#eeca3b", "#e45756"]));
                input.style.specific.insert("value_formatter".to_string(), json!("{c} %"));
            }
            let png = render_chart_png(&ChartInput::Gauge(input), 360.0, 240.0, PRINT_PIXELS_PER_POINT).unwrap();
            std::fs::write(path, png).unwrap();
        }
    }

    #[test]
    fn a_scatter_chart_is_drawn_from_its_points_and_its_trend_bubbles_and_scales_change_the_picture() {
        let draw = |input: &ScatterChartInput| render_chart_png(&ChartInput::Scatter(input.clone()), 400.0, 260.0, 1.0).expect("the library accepts it");
        let plain = sample_scatter_chart();
        let options = scatter_chart_options(&plain, 400.0, 260.0);
        // The points are one flat list: x, y, and the size only for bubbles.
        assert_eq!(options["series_list"][0]["data"].as_array().unwrap().len(), 20);
        assert!(options.get("bubble").is_none());
        let mut bubbles = plain.clone();
        bubbles.bubble = true;
        let options = scatter_chart_options(&bubbles, 400.0, 260.0);
        assert_eq!(options["series_list"][0]["data"].as_array().unwrap().len(), 30);
        assert_eq!(options["bubble"], true);
        let base = draw(&plain);
        assert!(draw(&bubbles) != base, "bubbles are not plain points");
        let with = |pairs: &[(&str, Value)]| {
            let mut input = plain.clone();
            for (key, value) in pairs {
                input.style.specific.insert(key.to_string(), value.clone());
            }
            draw(&input)
        };
        for (key, value) in [
            ("regression", json!("linear")),
            ("marginal", json!({})),
            ("contour", json!({})),
        ] {
            assert!(with(&[(key, value.clone())]) != base, "{key} changes the chart");
        }
        // The scale along the bottom has the settings of a value axis, and its own text.
        let mut scaled = plain.clone();
        scaled.style.x_value_axis.insert("axis_font_size".to_string(), json!(24));
        scaled.x_suffix = " cm".to_string();
        let options = scatter_chart_options(&scaled, 400.0, 260.0);
        assert_eq!(options["x_axis_config"], json!({ "axis_font_size": 24, "axis_formatter": "{c} cm" }));
        assert!(draw(&scaled) != base);
        // A marker of a set is its own.
        let mut marked = plain.clone();
        marked.sets[1].style.insert("symbol".to_string(), json!({ "type": "rect", "size": 4 }));
        let options = scatter_chart_options(&marked, 400.0, 260.0);
        assert_eq!(options["series_symbols"][1], json!({ "type": "rect", "size": 4 }));
        assert_eq!(options["series_symbols"][0], json!({ "type": "circle" }), "a set with none has the circle the settings show");
        assert_eq!(options["series_symbol_sizes"], json!([3.0, 4.0]));
        assert!(draw(&marked) != base, "the marker of a set");
    }

    #[test]
    fn writes_a_sample_scatter_for_inspection() {
        if let Ok(path) = std::env::var("AKHSIA_SCATTER_PNG") {
            let mut input = sample_scatter_chart();
            if std::env::var("AKHSIA_SCATTER_BUBBLES").is_ok() {
                input.bubble = true;
            }
            input.style.specific.insert("regression".to_string(), json!("linear"));
            let png = render_chart_png(&ChartInput::Scatter(input), 400.0, 260.0, PRINT_PIXELS_PER_POINT).unwrap();
            std::fs::write(path, png).unwrap();
        }
    }

    #[test]
    fn writes_a_sample_pie_for_inspection() {
        if let Ok(path) = std::env::var("AKHSIA_PIE_PNG") {
            let mut input = pie_sample();
            for (slice, color) in input.slices.iter_mut().zip(["#4c78a8", "#f58518", "#54a24b"]) {
                slice.color = Some(color.to_string());
            }
            // With AKHSIA_PIE_RINGS, two rings that share a colour for North, whose repeat has no text, so
            // the legend lists it once, and a smaller outer radius.
            if std::env::var("AKHSIA_PIE_RINGS").is_ok() {
                let slice = |name: &str, value: f64, color: &str, ring: usize| PieSlice { name: name.to_string(), value, color: Some(color.to_string()), ring };
                input.slices = vec![
                    slice("", 40.0, "#4c78a8", 0),
                    slice("South", 25.0, "#f58518", 0),
                    slice("North", 30.0, "#4c78a8", 1),
                    slice("South", 20.0, "#54a24b", 1),
                ];
                input.style.specific.insert("inner_radius".to_string(), json!(20));
                input.style.specific.insert("radius".to_string(), json!(70));
            }
            let png = render_chart_png(&ChartInput::Pie(input), 360.0, 216.0, PRINT_PIXELS_PER_POINT).unwrap();
            std::fs::write(path, png).unwrap();
        }
    }

    #[test]
    fn bars_are_drawn_side_by_side_stacked_or_as_shares_vertical_or_horizontal() {
        let draw = |kind: AxisKind, stacking: Stacking| {
            let mut input = sample();
            input.kind = kind;
            input.stacking = stacking;
            input.series[1].color = Some("#2874a6".to_string());
            render_axis_chart_png(&input, 360.0, 216.0, 1.0).unwrap()
        };
        let line = draw(AxisKind::Line, Stacking::SideBySide);
        let bars = draw(AxisKind::Bar, Stacking::SideBySide);
        let stacked = draw(AxisKind::Bar, Stacking::Stacked);
        let shares = draw(AxisKind::Bar, Stacking::Shares);
        let across = draw(AxisKind::HorizontalBar, Stacking::SideBySide);
        let across_stacked = draw(AxisKind::HorizontalBar, Stacking::Stacked);
        let all = [&line, &bars, &stacked, &shares, &across, &across_stacked];
        for (index, picture) in all.iter().enumerate() {
            for other in &all[index + 1..] {
                assert_ne!(picture, other, "every variant is a picture of its own");
            }
        }
        // What the library is given: a stack for every series, and shares for the shares.
        let mut input = sample();
        input.kind = AxisKind::Bar;
        input.stacking = Stacking::Stacked;
        let options = axis_chart_options(&input, 360.0, 216.0);
        assert!(options["series_list"].as_array().unwrap().iter().all(|line| line["stack"] == "stack"));
        assert!(options.get("stack_percent").is_none());
        input.stacking = Stacking::Shares;
        assert_eq!(axis_chart_options(&input, 360.0, 216.0)["stack_percent"], true);
        input.stacking = Stacking::SideBySide;
        assert!(axis_chart_options(&input, 360.0, 216.0)["series_list"][0].get("stack").is_none());
    }

    #[test]
    fn a_waterfall_is_drawn_from_its_steps_and_its_connectors_colours_and_width_change_the_picture() {
        let draw = |input: &AxisChartInput| render_axis_chart_png(input, 360.0, 216.0, 1.0).expect("the library accepts it");
        let plain = sample_waterfall_chart();
        let options = axis_chart_options(&plain, 360.0, 216.0);
        assert_eq!(options["data"], json!([[100.0, false], [60.0, false], [-45.0, false], [-15.0, false], [0.0, true]]));
        assert!(options.get("series_list").is_none(), "a waterfall has steps, not series");
        assert_eq!(options["x_axis_data"][4], "Profit");
        let base = draw(&plain);
        let with = |key: &str, value: Value| {
            let mut input = plain.clone();
            input.style.specific.insert(key.to_string(), value);
            draw(&input)
        };
        assert_ne!(base, with("connector_line_show", json!(false)), "the lines between the bars are gone");
        assert_ne!(base, with("connector_line_dash_array", json!("")), "solid lines");
        assert_ne!(base, with("bar_width_ratio", json!(0.3)), "thin bars");
        for key in ["increase_color", "decrease_color", "total_color"] {
            assert_ne!(base, with(key, json!("#cc00cc")), "{key} is a colour of the bars");
        }
        assert_ne!(base, with("label_show", json!(false)), "no values on the bars");
        // A total shows the running sum of the steps before it, which is 100 here.
        let mut explicit = plain.clone();
        explicit.series[0].values[4] = Some(100.0);
        assert!(draw(&explicit) == base, "the same sum written out is the same chart");
    }

    #[test]
    fn writes_a_sample_waterfall_for_inspection() {
        if let Ok(path) = std::env::var("AKHSIA_WATERFALL_PNG") {
            let png = render_axis_chart_png(&sample_waterfall_chart(), 360.0, 216.0, PRINT_PIXELS_PER_POINT).unwrap();
            std::fs::write(path, png).unwrap();
        }
    }

    #[test]
    fn the_settings_of_a_bar_chart_reach_the_library() {
        let mut input = sample();
        input.kind = AxisKind::Bar;
        input.style.specific.insert("radius".to_string(), json!(8));
        input.style.specific.insert("series_label_position".to_string(), json!("inside"));
        let rounded = render_axis_chart_png(&input, 360.0, 216.0, 1.0).expect("the library accepts them");
        input.style.specific.clear();
        assert_ne!(rounded, render_axis_chart_png(&input, 360.0, 216.0, 1.0).unwrap(), "rounded corners are seen");
        input.kind = AxisKind::HorizontalBar;
        input.style.specific.insert("series_label_position".to_string(), json!("left"));
        assert!(render_axis_chart_png(&input, 360.0, 216.0, 1.0).is_ok());
    }

    #[test]
    fn a_chart_with_no_data_still_draws() {
        let empty = AxisChartInput::default();
        assert!(render_axis_chart_png(&empty, 200.0, 120.0, 1.0).is_ok());
    }

    #[test]
    fn a_frame_without_size_is_refused_and_a_huge_one_is_limited() {
        assert!(render_axis_chart_png(&sample(), 0.0, 100.0, 1.0).is_err());
        assert_eq!(pixel_size(100000.0, 10.0, PRINT_PIXELS_PER_POINT), (MAX_PIXELS_PER_SIDE, 42));
        assert_eq!(pixel_size(0.1, 0.1, 1.0), (1, 1));
    }

    /// Writes a sample chart for looking at, when `AKHSIA_CHART_PNG` names a file.
    #[test]
    fn writes_a_sample_chart_for_inspection() {
        if let Ok(path) = std::env::var("AKHSIA_CHART_PNG") {
            let mut input = sample();
            // With AKHSIA_CHART_TWO_AXES, the second line is measured on a right axis of its own.
            if std::env::var("AKHSIA_CHART_TWO_AXES").is_ok() {
                input.two_y_axes = true;
                input.series[1].y_axis_index = 1;
                input.series[1].color = Some("#2874a6".to_string());
                input.series[1].values = [2.1, 2.6, 3.0, 2.2, 3.4].map(Some).to_vec();
                input.y2_suffix = " %".to_string();
                input.style.y_axis_right.insert("axis_title".to_string(), json!("Rate"));
            }
            // With AKHSIA_CHART_KIND=bar or hbar, and AKHSIA_CHART_STACK=stack or percent, the bar variants.
            match std::env::var("AKHSIA_CHART_KIND").as_deref() {
                Ok("bar") => input.kind = AxisKind::Bar,
                Ok("hbar") => input.kind = AxisKind::HorizontalBar,
                _ => {}
            }
            match std::env::var("AKHSIA_CHART_STACK").as_deref() {
                Ok("stack") => input.stacking = Stacking::Stacked,
                Ok("percent") => input.stacking = Stacking::Shares,
                _ => {}
            }
            input.series[1].color = Some("#2874a6".to_string());
            let png = render_axis_chart_png(&input, 360.0, 216.0, PRINT_PIXELS_PER_POINT).unwrap();
            std::fs::write(path, png).unwrap();
        }
    }
}
