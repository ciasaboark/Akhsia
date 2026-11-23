//! The style options of a chart: what each part of it (the title, the legend, an axis, the grid and
//! the data labels) lets the user change, and how a chosen value reaches the chart library.
//!
//! One table describes every option: its name, the control it is shown with, the part of the chart
//! it belongs to, and the option of `charts-rs` it sets. The panels of the parts are built from this
//! table, and [`apply`] turns the values a chart has saved into the options the library is given, so
//! an option is added in one place. A test compares the table with the library's own option tables
//! (`chart_schema.json`, made by `tools/chart-schema`), so an option the library drops or changes
//! is found when the library is upgraded.
//!
//! A chart saves only the values that differ from the default, by option id. Options with no value
//! leave the library's own look.

use std::collections::BTreeMap;

use serde_json::{Map, Number, Value};

use crate::state::{ChartComponentV1, ChartFamilyV1, ChartTypeV1};

/// The control an option is shown with, and the values it takes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum StyleKind {
    /// A switch.
    Toggle { default: bool },
    /// Free text; empty means none.
    Text,
    /// One of a list, as (value, label).
    Choice { choices: &'static [(&'static str, &'static str)], default: &'static str },
    /// A number in a range; with no digits it is a whole number.
    Number { min: f64, max: f64, step: f64, digits: u32, default: f64 },
    /// A number that may be left empty, which leaves it to the library.
    OptionalNumber { digits: u32 },
    /// A colour; none leaves it to the theme.
    Color,
    /// The list of segments of the scale of a gauge, which the user adds to and removes from.
    Segments,
}

/// One segment of the scale of a gauge, as the user saved it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Segment {
    /// Where the segment starts; none for the first, which starts at the foot of the scale.
    pub(crate) start: Option<f64>,
    /// The colour as `#rrggbb`; none takes the theme's colour for its place in the list.
    pub(crate) color: Option<String>,
}

/// Reads the saved segments in the order they were saved, the first being the one below the first
/// threshold. Anything that is not a segment is left out.
pub(crate) fn read_segments(value: &Value) -> Vec<Segment> {
    let color = |entry: &Value| entry.get("color").and_then(Value::as_str).filter(|color| !color.is_empty()).map(str::to_string);
    let Some(list) = value.as_array() else { return Vec::new() };
    let mut segments = vec![Segment { start: None, color: list.first().and_then(color) }];
    segments.extend(list.iter().skip(1).filter_map(|entry| Some(Segment { start: Some(entry.get("at").and_then(Value::as_f64).filter(|at| at.is_finite())?), color: color(entry) })));
    segments
}

/// Returns the segments in order of where they start, the first still first. Segments that start in the
/// same place stay in the order they were saved, which is the order they were added in.
pub(crate) fn ordered_segments(segments: &[Segment]) -> Vec<Segment> {
    let mut rest: Vec<Segment> = segments.iter().skip(1).cloned().collect();
    rest.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    segments.iter().take(1).cloned().chain(rest).collect()
}

/// Returns the segments the chart draws, in order, each with its colour: the one chosen, or the theme's
/// for its place in the ordered list. Of segments that start in the same place only the one added last is
/// drawn.
pub(crate) fn drawn_segments(saved: &[Segment], theme: &str) -> Vec<Segment> {
    let mut drawn: Vec<Segment> = Vec::new();
    for (index, mut segment) in ordered_segments(saved).into_iter().enumerate() {
        segment.color = Some(segment.color.unwrap_or_else(|| theme_series_color(theme, index)));
        if segment.start.is_some() && drawn.last().is_some_and(|last| last.start == segment.start) {
            drawn.pop();
        }
        drawn.push(segment);
    }
    drawn
}

/// Returns the smallest and largest value of the scale of a gauge: what the user chose, or the library's
/// own 0 and 100.
pub(crate) fn gauge_scale(style: &BTreeMap<String, Value>) -> (f64, f64) {
    let chosen = |id: &str, default: f64| style.get(id).and_then(Value::as_f64).filter(|value| value.is_finite()).unwrap_or(default);
    (chosen("gauge.min", 0.0), chosen("gauge.max", 100.0))
}

/// Returns which of the segments (as [`read_segments`] puts them in order) show on a scale from `low` to
/// `high`: the one that is running at the foot of the scale, which may have started below it, and each
/// one that starts before the top. A segment that starts at the top or beyond it, or that ends before the
/// foot, is not drawn, whatever the user chose for it.
pub(crate) fn visible_segments(segments: &[Segment], low: f64, high: f64) -> std::ops::Range<usize> {
    let first = segments.iter().rposition(|segment| segment.start.is_none_or(|start| start <= low)).unwrap_or(0);
    let end = segments.iter().take_while(|segment| segment.start.is_none_or(|start| start < high)).count();
    first..end.max(first + 1)
}

/// Returns the saved form of segments, as [`read_segments`] reads it.
pub(crate) fn write_segments(segments: &[Segment]) -> Value {
    Value::Array(
        segments
            .iter()
            .map(|segment| {
                let mut entry = Map::new();
                if let Some(start) = segment.start {
                    entry.insert("at".to_string(), number(start, 6));
                }
                if let Some(color) = &segment.color {
                    entry.insert("color".to_string(), Value::from(color.as_str()));
                }
                Value::Object(entry)
            })
            .collect(),
    )
}

/// How an option reaches the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Maps {
    /// The value is the library's value for this chart option.
    Chart(&'static str),
    /// The value is the library's value for the first value axis.
    YAxis(&'static str),
    /// A switch for bold, written as the library's font weight.
    Weight(&'static str),
    /// A number of degrees, written in radians.
    Degrees(&'static str),
    /// One number for all four sides of a margin.
    Margin(&'static str),
    /// A switch for showing an axis, written as the library's `hidden` the other way round.
    NotHidden(&'static str),
    /// Whether the grid is drawn, which the library does by the colour of its lines.
    GridVisible,
    /// Whether the data labels are drawn; the chart sets it on each of its lines.
    DataLabels,
    /// Something the chart does itself, not the library: the text around the labels of an axis,
    /// which is put together with its pair, the order of the categories, and which entries the
    /// legend lists.
    Handled,
    /// The value is the library's value for this option of a line.
    Series(&'static str),
    /// The value is the library's value for this field of a line's marker.
    Symbol(&'static str),
    /// A switch that marks the highest or lowest point of a line (`max` or `min`).
    MarkPoint(&'static str),
    /// A switch that draws a line across the chart at the average, highest or lowest value.
    MarkLine(&'static str),
    /// The value is the library's value for this option of the chart type's own, such as the hole of
    /// a pie or the corners of a bar.
    Specific(&'static str),
    /// A switch for the labels beside the slices of a pie, which the library hides by asking for
    /// them only on slices wider than a whole turn.
    PieLabels,
}

/// One option a part of a chart offers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StyleOption {
    /// The id the value is saved under.
    pub(crate) id: &'static str,
    /// The part of the chart it belongs to; none is the chart as a whole.
    pub(crate) component: Option<ChartComponentV1>,
    /// The heading of the group of settings it is in.
    pub(crate) group: &'static str,
    /// The name shown to the user.
    pub(crate) label: &'static str,
    /// A few words about what it does.
    pub(crate) hint: &'static str,
    /// The control and its values.
    pub(crate) kind: StyleKind,
    /// The library option it sets.
    pub(crate) maps: Maps,
    /// The kind of chart that has the option, or `None` when every kind does.
    pub(crate) family: Option<crate::state::ChartFamilyV1>,
    /// The chart types that have it, among those of its family; empty is all of them.
    pub(crate) types: &'static [ChartTypeV1],
}

impl StyleOption {
    /// The same option, offered only by charts of one family.
    const fn only(self, family: crate::state::ChartFamilyV1) -> Self {
        Self { family: Some(family), ..self }
    }

    /// The same option, offered only by some chart types.
    const fn for_types(self, types: &'static [ChartTypeV1]) -> Self {
        Self { types, ..self }
    }

    /// Whether a chart of this type has the option.
    pub(crate) fn applies_to(&self, chart_type: crate::state::ChartTypeV1) -> bool {
        self.family.is_none_or(|family| family == chart_type.family()) && (self.types.is_empty() || self.types.contains(&chart_type))
    }
}

pub(crate) const ID_X_PREFIX: &str = "x_axis.prefix";
pub(crate) const ID_X_SUFFIX: &str = "x_axis.suffix";
pub(crate) const ID_X_SORT: &str = "x_axis.sort";
/// The width of every line of the chart. The library has one for the whole chart, not one for each
/// line, so it is saved with the chart and not with a series.
pub(crate) const ID_SERIES_WIDTH: &str = "series.line_width";
pub(crate) const ID_Y_PREFIX: &str = "y_axis.prefix";
pub(crate) const ID_Y_SUFFIX: &str = "y_axis.suffix";
pub(crate) const ID_DATA_LABELS: &str = "data_labels.show";
/// Whether entries of the legend with the same text and colour are listed once. The chart does it,
/// by leaving the text off the repeats, so the library is not asked for anything.
pub(crate) const ID_LEGEND_UNIQUE: &str = "legend.unique";
/// How the bars of a bar chart stand together: side by side, stacked, or stacked as shares. The chart
/// does it, by giving its series a stack, so the library is not asked for it as an option.
pub(crate) const ID_STACKING: &str = "bars.stack";
/// How the areas of an area chart stand together: overlapping, stacked, or stacked as shares. The chart does it,
/// by giving its series a stack, so the library is not asked for it as an option.
pub(crate) const ID_AREA_STACKING: &str = "areas.stack";
/// How the histograms of several samples stand together: over each other, or stacked. The chart does it, by
/// giving its series a stack, so the library is not asked for it as an option.
pub(crate) const ID_HISTOGRAM_STACKING: &str = "bins.stack";
/// How the lines between the bars of a waterfall are drawn: dashed, solid or not at all.
pub(crate) const ID_CONNECTORS: &str = "bars.connectors";
/// The segments of the scale of a gauge, saved as a list: the first has only a colour (it is the
/// segment below the first threshold), and each after it has the number where it starts and a colour.
pub(crate) const ID_SEGMENTS: &str = "gauge.segments";
/// Whether a scatter chart has histograms of its points beside its plot.
pub(crate) const ID_HISTOGRAMS: &str = "scatter.histograms";
/// Whether the scales of a scatter chart start at zero, or fit the points.
pub(crate) const ID_FROM_ZERO: &str = "scatter.from_zero";
/// Whether a scatter chart has density contours under its points.
pub(crate) const ID_CONTOURS: &str = "scatter.contours";
/// The types of chart that have bars.
const BAR_TYPES: [ChartTypeV1; 2] = [ChartTypeV1::Bar, ChartTypeV1::HorizontalBar];
/// The types of chart that draw their values as bars or lines on axes with a legend: all but the waterfall.
const SERIES_CHART_TYPES: [ChartTypeV1; 4] = [ChartTypeV1::Line, ChartTypeV1::Area, ChartTypeV1::Bar, ChartTypeV1::HorizontalBar];
/// The types of chart that are an area chart.
const AREA_TYPES: [ChartTypeV1; 1] = [ChartTypeV1::Area];
/// The types of chart whose x axis has a label for each category, which the numbers of a histogram do not.
const CATEGORY_AXIS_TYPES: [ChartTypeV1; 5] = [ChartTypeV1::Line, ChartTypeV1::Area, ChartTypeV1::Bar, ChartTypeV1::HorizontalBar, ChartTypeV1::Waterfall];
/// The types of chart that are a radar chart.
const RADAR_TYPES: [ChartTypeV1; 1] = [ChartTypeV1::Radar];
/// The types of chart that are a treemap.
const TREEMAP_TYPES: [ChartTypeV1; 1] = [ChartTypeV1::Treemap];
/// The types of chart that are a heatmap.
const HEATMAP_TYPES: [ChartTypeV1; 1] = [ChartTypeV1::Heatmap];
/// The types of chart with a value axis up the side, which a heatmap, whose rows are labels, has not.
const VALUE_AXIS_TYPES: [ChartTypeV1; 8] =
    [ChartTypeV1::Line, ChartTypeV1::Area, ChartTypeV1::Bar, ChartTypeV1::HorizontalBar, ChartTypeV1::Histogram, ChartTypeV1::Waterfall, ChartTypeV1::Scatter, ChartTypeV1::Gauge];
/// The types of chart that are a funnel.
const FUNNEL_TYPES: [ChartTypeV1; 1] = [ChartTypeV1::Funnel];
/// The types of chart that are a histogram.
const HISTOGRAM_TYPES: [ChartTypeV1; 1] = [ChartTypeV1::Histogram];
/// The types of chart that are a waterfall.
const WATERFALL_TYPES: [ChartTypeV1; 1] = [ChartTypeV1::Waterfall];
/// The types of chart that are a scatter.
const SCATTER_TYPES: [ChartTypeV1; 1] = [ChartTypeV1::Scatter];
/// The types of chart that are a dial.
const GAUGE_TYPES: [ChartTypeV1; 1] = [ChartTypeV1::Gauge];
/// The types of chart that are a circle.
const PIE_TYPES: [ChartTypeV1; 1] = [ChartTypeV1::Pie];

const ALIGNMENTS: &[(&str, &str)] = &[("left", "Left"), ("center", "Centre"), ("right", "Right")];

use ChartComponentV1 as C;
use Maps as M;
use StyleKind as K;

/// An option of one part of the chart.
const fn opt(
    id: &'static str,
    component: ChartComponentV1,
    group: &'static str,
    label: &'static str,
    hint: &'static str,
    kind: StyleKind,
    maps: Maps,
) -> StyleOption {
    StyleOption { id, component: Some(component), group, label, hint, kind, maps, family: None, types: &[] }
}

/// An option of the chart as a whole.
const fn chart_opt(
    id: &'static str,
    group: &'static str,
    label: &'static str,
    hint: &'static str,
    kind: StyleKind,
    maps: Maps,
) -> StyleOption {
    StyleOption { id, component: None, group, label, hint, kind, maps, family: None, types: &[] }
}

/// The looks the library offers as themes.
const THEMES: &[(&str, &str)] = &[
    ("light", "Light"),
    ("dark", "Dark"),
    ("ant", "Ant"),
    ("vintage", "Vintage"),
    ("shine", "Shine"),
    ("walden", "Walden"),
    ("westeros", "Westeros"),
    ("chalk", "Chalk"),
    ("grafana", "Grafana"),
    ("shadcn", "Shadcn"),
];

/// Every option, in the order they are shown.
pub(crate) static OPTIONS: &[StyleOption] = &[
    // --- The chart as a whole ---
    chart_opt("chart.theme", "Look", "Theme", "The colours of the text, lines and background", K::Choice { choices: THEMES, default: "light" }, M::Chart("theme")),
    chart_opt("chart.padding", "Look", "Padding", "Space around the chart inside its frame", K::Number { min: 0.0, max: 60.0, step: 1.0, digits: 0, default: 5.0 }, M::Margin("margin")),
    chart_opt(
        ID_SERIES_WIDTH,
        "Line",
        "Line width",
        "Every line in the chart has this width",
        K::Number { min: 0.5, max: 12.0, step: 0.5, digits: 1, default: 2.0 },
        M::Chart("series_stroke_width"),
    )
    .for_types(&[ChartTypeV1::Line, ChartTypeV1::Area, ChartTypeV1::Radar]),
    // --- Title and subtitle ---
    opt("title.text", C::Title, "Title", "Text", "Leave empty for no title", K::Text, M::Chart("title_text")),
    opt("title.size", C::Title, "Title", "Size", "", K::Number { min: 6.0, max: 72.0, step: 1.0, digits: 0, default: 18.0 }, M::Chart("title_font_size")),
    opt("title.bold", C::Title, "Title", "Bold", "", K::Toggle { default: true }, M::Weight("title_font_weight")),
    opt("title.color", C::Title, "Title", "Colour", "", K::Color, M::Chart("title_font_color")),
    opt("title.align", C::Title, "Title", "Alignment", "", K::Choice { choices: ALIGNMENTS, default: "center" }, M::Chart("title_align")),
    opt("subtitle.text", C::Title, "Subtitle", "Text", "Shown under the title; leave empty for none", K::Text, M::Chart("sub_title_text")),
    opt("subtitle.size", C::Title, "Subtitle", "Size", "", K::Number { min: 6.0, max: 72.0, step: 1.0, digits: 0, default: 14.0 }, M::Chart("sub_title_font_size")),
    opt("subtitle.color", C::Title, "Subtitle", "Colour", "", K::Color, M::Chart("sub_title_font_color")),
    opt("subtitle.align", C::Title, "Subtitle", "Alignment", "", K::Choice { choices: ALIGNMENTS, default: "center" }, M::Chart("sub_title_align")),
    // --- Legend ---
    opt("legend.show", C::Legend, "Legend", "Show the legend", "", K::Toggle { default: true }, M::Chart("legend_show")),
    opt(
        "legend.position",
        C::Legend,
        "Legend",
        "Position",
        "",
        K::Choice { choices: &[("top", "Top"), ("bottom", "Bottom"), ("left", "Left"), ("right", "Right")], default: "top" },
        M::Chart("legend_position"),
    ),
    opt(
        ID_LEGEND_UNIQUE,
        C::Legend,
        "Legend",
        "Show each entry once",
        "Entries with the same text and colour are listed once; the others of them are left out of the legend only",
        K::Toggle { default: false },
        M::Handled,
    ),
    opt("legend.align", C::Legend, "Legend", "Alignment", "", K::Choice { choices: ALIGNMENTS, default: "center" }, M::Chart("legend_align")),
    opt(
        "legend.marker",
        C::Legend,
        "Legend",
        "Marker",
        "The shape drawn beside each name",
        K::Choice {
            choices: &[("normal", "Line with a dot"), ("rect", "Rectangle"), ("round_rect", "Rounded rectangle"), ("circle", "Circle")],
            default: "normal",
        },
        M::Chart("legend_category"),
    ),
    opt("legend.size", C::Legend, "Text", "Size", "", K::Number { min: 6.0, max: 72.0, step: 1.0, digits: 0, default: 14.0 }, M::Chart("legend_font_size")),
    opt("legend.color", C::Legend, "Text", "Colour", "", K::Color, M::Chart("legend_font_color")),
    // --- X axis ---
    opt(ID_X_PREFIX, C::XAxis, "Labels", "Prefix", "Text put before each label", K::Text, M::Handled),
    opt(ID_X_SUFFIX, C::XAxis, "Labels", "Suffix", "Text put after each label", K::Text, M::Handled),
    opt(
        ID_X_SORT,
        C::XAxis,
        "Labels",
        "Order",
        "Numbers and dates go by value; text goes by its letters and digits as written",
        K::Choice { choices: &[("", "As in the data"), ("asc", "Ascending"), ("desc", "Descending")], default: "" },
        M::Handled,
    )
    .for_types(&SERIES_CHART_TYPES),
    opt("x_axis.size", C::XAxis, "Labels", "Size", "", K::Number { min: 6.0, max: 72.0, step: 1.0, digits: 0, default: 14.0 }, M::Chart("x_axis_font_size")),
    opt("x_axis.color", C::XAxis, "Labels", "Colour", "", K::Color, M::Chart("x_axis_font_color")),
    opt(
        "x_axis.rotate",
        C::XAxis,
        "Labels",
        "Rotation",
        "Degrees; tilt the labels when they are long",
        K::Number { min: 0.0, max: 90.0, step: 5.0, digits: 0, default: 0.0 },
        M::Degrees("x_axis_name_rotate"),
    ),
    opt(
        "x_axis.overflow",
        C::XAxis,
        "Labels",
        "When they do not fit",
        "",
        K::Choice { choices: &[("thin", "Leave some out"), ("rotate", "Rotate them"), ("ellipsis", "Cut them short")], default: "thin" },
        M::Chart("x_axis_label_overflow"),
    )
    .for_types(&CATEGORY_AXIS_TYPES),
    opt("x_axis.show", C::XAxis, "Axis", "Show the axis", "", K::Toggle { default: true }, M::NotHidden("x_axis_hidden")),
    opt("x_axis.title", C::XAxis, "Axis", "Title", "Written under the labels", K::Text, M::Chart("x_axis_title")),
    opt("x_axis.line_color", C::XAxis, "Axis", "Line colour", "", K::Color, M::Chart("x_axis_stroke_color")),
    opt("x_axis.line_width", C::XAxis, "Axis", "Line width", "", K::Number { min: 0.5, max: 10.0, step: 0.5, digits: 1, default: 1.0 }, M::Chart("x_axis_stroke_width")),
    opt("x_axis.gap", C::XAxis, "Axis", "Leave a gap at the ends", "Points sit in the middle of their category", K::Toggle { default: true }, M::Chart("x_boundary_gap"))
        .for_types(&CATEGORY_AXIS_TYPES),
    // --- Y axis ---
    opt(ID_Y_PREFIX, C::YAxis, "Labels", "Prefix", "Text put before each label", K::Text, M::Handled),
    opt(ID_Y_SUFFIX, C::YAxis, "Labels", "Suffix", "Text put after each label", K::Text, M::Handled),
    opt("y_axis.size", C::YAxis, "Labels", "Size", "", K::Number { min: 6.0, max: 72.0, step: 1.0, digits: 0, default: 14.0 }, M::YAxis("axis_font_size")),
    opt("y_axis.color", C::YAxis, "Labels", "Colour", "", K::Color, M::YAxis("axis_font_color")),
    opt("y_axis.show", C::YAxis, "Axis", "Show the axis", "", K::Toggle { default: true }, M::NotHidden("y_axis_hidden")),
    opt("y_axis.title", C::YAxis, "Axis", "Title", "", K::Text, M::YAxis("axis_title")),
    opt("y_axis.min", C::YAxis, "Axis", "Smallest value", "Empty is worked out from the data", K::OptionalNumber { digits: 6 }, M::YAxis("axis_min")).for_types(&VALUE_AXIS_TYPES),
    opt("y_axis.max", C::YAxis, "Axis", "Largest value", "Empty is worked out from the data", K::OptionalNumber { digits: 6 }, M::YAxis("axis_max")).for_types(&VALUE_AXIS_TYPES),
    opt(
        "y_axis.scale",
        C::YAxis,
        "Axis",
        "Scale",
        "",
        K::Choice { choices: &[("linear", "Linear"), ("log", "Logarithmic")], default: "linear" },
        M::YAxis("axis_scale"),
    )
    .for_types(&VALUE_AXIS_TYPES),
    opt("y_axis.inverse", C::YAxis, "Axis", "Upside down", "The largest values at the bottom", K::Toggle { default: false }, M::YAxis("axis_inverse")).for_types(&VALUE_AXIS_TYPES),
    opt("y_axis.line_color", C::YAxis, "Axis", "Line colour", "", K::Color, M::YAxis("axis_stroke_color")),
    opt("y_axis.line_width", C::YAxis, "Axis", "Line width", "", K::Number { min: 0.5, max: 10.0, step: 0.5, digits: 1, default: 1.0 }, M::YAxis("axis_stroke_width")),
    // --- Grid ---
    opt("grid.show", C::Grid, "Grid", "Show the grid", "", K::Toggle { default: true }, M::GridVisible),
    opt("grid.color", C::Grid, "Grid", "Colour", "", K::Color, M::Chart("grid_stroke_color")),
    opt("grid.width", C::Grid, "Grid", "Line width", "", K::Number { min: 0.5, max: 10.0, step: 0.5, digits: 1, default: 1.0 }, M::Chart("grid_stroke_width")),
    opt(
        "grid.dash",
        C::Grid,
        "Grid",
        "Line style",
        "",
        K::Choice { choices: &[("", "Solid"), ("4,2", "Dashed"), ("1,2", "Dotted")], default: "" },
        M::Chart("grid_stroke_dash_array"),
    ),
    // --- Data labels ---
    opt(ID_DATA_LABELS, C::DataLabels, "Data labels", "Show the value of each point", "", K::Toggle { default: false }, M::DataLabels).for_types(&SERIES_CHART_TYPES),
    opt("data_labels.size", C::DataLabels, "Text", "Size", "", K::Number { min: 6.0, max: 72.0, step: 1.0, digits: 0, default: 14.0 }, M::Chart("series_label_font_size")),
    opt("data_labels.color", C::DataLabels, "Text", "Colour", "", K::Color, M::Chart("series_label_font_color")),
    opt("data_labels.bold", C::DataLabels, "Text", "Bold", "", K::Toggle { default: false }, M::Weight("series_label_font_weight")),
    opt("data_labels.overlap", C::DataLabels, "Data labels", "Hide labels that overlap", "", K::Toggle { default: false }, M::Chart("series_label_hide_overlap")).for_types(&SERIES_CHART_TYPES),
    // --- The circle of a pie ---
    opt("pie.hole", C::Pie, "Shape", "Hole in the middle", "Its width in points; 0 is a whole pie", K::Number { min: 0.0, max: 300.0, step: 5.0, digits: 0, default: 0.0 }, M::Specific("inner_radius")).for_types(&PIE_TYPES),
    opt("pie.radius", C::Pie, "Shape", "Outer radius", "Points; empty is as large as fits, and a pie is never larger than that", K::OptionalNumber { digits: 0 }, M::Specific("radius")).for_types(&PIE_TYPES),
    opt("pie.rose", C::Pie, "Shape", "Rose chart", "A slice reaches as far as its value, not as wide", K::Toggle { default: false }, M::Specific("rose_type")).for_types(&PIE_TYPES),
    opt("pie.corner", C::Pie, "Shape", "Rounded corners", "Points; how much the corners of the slices are rounded", K::Number { min: 0.0, max: 30.0, step: 1.0, digits: 0, default: 0.0 }, M::Specific("border_radius")).for_types(&PIE_TYPES),
    opt("pie.start", C::Pie, "Angles", "Start angle", "Degrees clockwise from the top", K::Number { min: -360.0, max: 360.0, step: 5.0, digits: 0, default: 0.0 }, M::Specific("start_angle")).for_types(&PIE_TYPES),
    opt("pie.end", C::Pie, "Angles", "End angle", "Empty is a full turn; -90 to 90 is the upper half", K::OptionalNumber { digits: 0 }, M::Specific("end_angle")).for_types(&PIE_TYPES),
    opt("pie.ring_gap", C::Pie, "Rings", "Gap between rings", "Points, when there is more than one ring", K::Number { min: 0.0, max: 40.0, step: 1.0, digits: 0, default: 6.0 }, M::Specific("ring_gap")).for_types(&PIE_TYPES),
    // --- The areas of an area chart ---
    opt(
        "areas.opacity",
        C::Areas,
        "Fill",
        "Opacity",
        "How solid the colour under each line is, in percent",
        K::Number { min: 5.0, max: 100.0, step: 5.0, digits: 0, default: 50.0 },
        M::Handled,
    )
    .for_types(&AREA_TYPES),
    opt(
        ID_AREA_STACKING,
        C::Areas,
        "Areas",
        "Stacking",
        "How the areas of a group stand together",
        K::Choice { choices: &[("", "Overlapping"), ("stack", "Stacked"), ("percent", "Stacked, as shares of the whole")], default: "" },
        M::Handled,
    )
    .for_types(&AREA_TYPES),
    // --- The web of a radar chart ---
    opt(
        "radar.shape",
        C::Radar,
        "Web",
        "Shape",
        "The rings round the centre: straight sides, one for each axis, or circles",
        K::Choice { choices: &[("polygon", "Straight sides"), ("circle", "Circles")], default: "polygon" },
        M::Specific("shape"),
    )
    .for_types(&RADAR_TYPES),
    opt("radar.rings", C::Radar, "Web", "Rings", "How many rings the scale is divided into", K::Number { min: 1.0, max: 12.0, step: 1.0, digits: 0, default: 5.0 }, M::Specific("split_number"))
        .for_types(&RADAR_TYPES),
    opt("radar.opacity", C::Radar, "Shapes", "Opacity", "How solid the colour inside each shape is, in percent", K::Number { min: 0.0, max: 100.0, step: 5.0, digits: 0, default: 20.0 }, M::Handled)
        .for_types(&RADAR_TYPES),
    // --- The tiles of a treemap ---
    opt("treemap.gap", C::Treemap, "Tiles", "Gap between tiles", "Points", K::Number { min: 0.0, max: 20.0, step: 1.0, digits: 0, default: 2.0 }, M::Specific("item_gap")).for_types(&TREEMAP_TYPES),
    // --- The cells of a heatmap ---
    opt("heatmap.low", C::Heatmap, "Colours", "Lowest value", "The colour of the smallest values", K::Color, M::Handled).for_types(&HEATMAP_TYPES),
    opt("heatmap.high", C::Heatmap, "Colours", "Highest value", "The colour of the largest values; the scale goes smoothly between the two", K::Color, M::Handled).for_types(&HEATMAP_TYPES),
    opt(
        "heatmap.steps",
        C::Heatmap,
        "Colours",
        "Colour steps",
        "Empty is a smooth scale; a number sorts the values into that many bands, each in one colour",
        K::OptionalNumber { digits: 0 },
        M::Handled,
    )
    .for_types(&HEATMAP_TYPES),
    opt("heatmap.min", C::Heatmap, "Range", "Value at the lowest colour", "Empty is 0", K::OptionalNumber { digits: 2 }, M::Handled).for_types(&HEATMAP_TYPES),
    opt("heatmap.max", C::Heatmap, "Range", "Value at the highest colour", "Empty is the largest value", K::OptionalNumber { digits: 2 }, M::Handled).for_types(&HEATMAP_TYPES),
    opt(
        "heatmap.label_size",
        C::Heatmap,
        "Cells",
        "Text size",
        "The size of the number written in each cell; a grid with many cells needs it smaller",
        K::Number { min: 6.0, max: 40.0, step: 1.0, digits: 0, default: 14.0 },
        M::Chart("series_label_font_size"),
    )
    .for_types(&HEATMAP_TYPES),
    opt(
        "heatmap.symbol",
        C::Heatmap,
        "Cells",
        "Shape",
        "A circle in each cell as large as its value, like a punch card, or the whole cell",
        K::Choice { choices: &[("rect", "Whole cell"), ("circle", "Circle")], default: "rect" },
        M::Handled,
    )
    .for_types(&HEATMAP_TYPES),
    // --- The stages of a funnel ---
    opt(
        "funnel.labels",
        C::Funnel,
        "Stages",
        "Labels",
        "Where the name and value of a stage are written",
        K::Choice { choices: &[("right", "Right of the stage"), ("left", "Left of the stage"), ("inside", "Inside the stage")], default: "right" },
        M::Specific("series_label_position"),
    )
    .for_types(&FUNNEL_TYPES),
    opt(
        "funnel.align",
        C::Funnel,
        "Stages",
        "Alignment",
        "Where the stages stand across the width of the chart",
        K::Choice { choices: ALIGNMENTS, default: "center" },
        M::Specific("funnel_align"),
    )
    .for_types(&FUNNEL_TYPES),
    opt("funnel.gap", C::Funnel, "Stages", "Gap between stages", "Points", K::Number { min: 0.0, max: 30.0, step: 1.0, digits: 0, default: 2.0 }, M::Specific("funnel_gap"))
        .for_types(&FUNNEL_TYPES),
    opt("funnel.min_width", C::Funnel, "Stages", "Narrowest end", "Points; the least width a stage may have, so a small one can still be seen", K::Number { min: 0.0, max: 200.0, step: 5.0, digits: 0, default: 20.0 }, M::Specific("min_width"))
        .for_types(&FUNNEL_TYPES),
    opt("funnel.ascending", C::Funnel, "Stages", "Smallest first", "Otherwise the largest stage is at the top", K::Toggle { default: false }, M::Specific("sort_ascending"))
        .for_types(&FUNNEL_TYPES),
    // --- The bins of a histogram ---
    opt(
        "bins.count",
        C::Bins,
        "Bins",
        "Number of bins",
        "Empty works it out from the number of values, and rounds the edges to round numbers",
        K::OptionalNumber { digits: 0 },
        M::Specific("bin_count"),
    )
    .for_types(&HISTOGRAM_TYPES),
    opt(
        "bins.width",
        C::Bins,
        "Bins",
        "Width of a bin",
        "Takes the place of the number of bins; the edges are multiples of it",
        K::OptionalNumber { digits: 4 },
        M::Specific("bin_width"),
    )
    .for_types(&HISTOGRAM_TYPES),
    opt("bins.from", C::Bins, "Range", "Start", "The left edge of the first bin; empty starts at the smallest value", K::OptionalNumber { digits: 4 }, M::Handled)
        .for_types(&HISTOGRAM_TYPES),
    opt("bins.to", C::Bins, "Range", "End", "The right edge of the last bin; empty ends at the largest value", K::OptionalNumber { digits: 4 }, M::Handled)
        .for_types(&HISTOGRAM_TYPES),
    opt(
        "bins.percent",
        C::Bins,
        "Bars",
        "Show shares",
        "Each bar is the share of its sample, in percent, so samples of different sizes compare",
        K::Toggle { default: false },
        M::Specific("percent"),
    )
    .for_types(&HISTOGRAM_TYPES),
    opt("bins.gap", C::Bins, "Bars", "Gap between bars", "Points", K::Number { min: 0.0, max: 20.0, step: 1.0, digits: 0, default: 1.0 }, M::Specific("bar_gap")).for_types(&HISTOGRAM_TYPES),
    opt(
        ID_HISTOGRAM_STACKING,
        C::Bins,
        "Bars",
        "Several samples",
        "How the histograms of a group stand together",
        K::Choice { choices: &[("", "Over each other"), ("stack", "Stacked")], default: "" },
        M::Handled,
    )
    .for_types(&HISTOGRAM_TYPES),
    // --- The bars of a bar chart ---
    opt(
        ID_STACKING,
        C::Bars,
        "Bars",
        "Stacking",
        "How the bars of a group stand together",
        K::Choice { choices: &[("", "Side by side"), ("stack", "Stacked"), ("percent", "Stacked, as shares of the whole")], default: "" },
        M::Handled,
    )
    .for_types(&BAR_TYPES),
    opt("bars.corner", C::Bars, "Bars", "Rounded corners", "Points; how much the ends of the bars are rounded", K::Number { min: 0.0, max: 30.0, step: 1.0, digits: 0, default: 0.0 }, M::Specific("radius"))
        .for_types(&[ChartTypeV1::Bar]),
    opt(
        "bars.labels.position",
        C::DataLabels,
        "Data labels",
        "Position",
        "Where the value is written on a bar",
        K::Choice { choices: &[("top", "Above the end"), ("inside", "Inside the bar")], default: "top" },
        M::Specific("series_label_position"),
    )
    .for_types(&[ChartTypeV1::Bar]),
    opt(
        "bars.labels.position_h",
        C::DataLabels,
        "Data labels",
        "Position",
        "Where the value is written on a bar",
        K::Choice { choices: &[("right", "Beside the end"), ("left", "Beside the start"), ("inside", "Inside the bar")], default: "right" },
        M::Specific("series_label_position"),
    )
    .for_types(&[ChartTypeV1::HorizontalBar]),
    // --- The bars of a waterfall ---
    opt("bars.waterfall.labels", C::DataLabels, "Data labels", "Show the value of each bar", "", K::Toggle { default: true }, M::Specific("label_show")).for_types(&WATERFALL_TYPES),
    opt(
        ID_CONNECTORS,
        C::Bars,
        "Bars",
        "Lines between the bars",
        "",
        K::Choice { choices: &[("dashed", "Dashed"), ("solid", "Solid"), ("none", "None")], default: "dashed" },
        M::Handled,
    )
    .for_types(&WATERFALL_TYPES),
    opt("bars.waterfall.width", C::Bars, "Bars", "Width", "As a share of the room each bar has", K::Number { min: 10.0, max: 100.0, step: 5.0, digits: 0, default: 60.0 }, M::Handled)
        .for_types(&WATERFALL_TYPES),
    opt("bars.increase", C::Bars, "Colours", "Increase", "", K::Color, M::Specific("increase_color")).for_types(&WATERFALL_TYPES),
    opt("bars.decrease", C::Bars, "Colours", "Decrease", "", K::Color, M::Specific("decrease_color")).for_types(&WATERFALL_TYPES),
    opt("bars.total", C::Bars, "Colours", "Total", "", K::Color, M::Specific("total_color")).for_types(&WATERFALL_TYPES),
    // --- The points of a scatter chart ---
    opt("scatter.bubble_min", C::Scatter, "Points", "Smallest bubble", "Radius in points, when the points have a size", K::Number { min: 1.0, max: 40.0, step: 1.0, digits: 0, default: 4.0 }, M::Specific("bubble_min_size"))
        .for_types(&SCATTER_TYPES),
    opt("scatter.bubble_max", C::Scatter, "Points", "Largest bubble", "Radius in points, when the points have a size", K::Number { min: 2.0, max: 100.0, step: 1.0, digits: 0, default: 30.0 }, M::Specific("bubble_max_size"))
        .for_types(&SCATTER_TYPES),
    opt(
        "scatter.trend",
        C::Scatter,
        "Trend line",
        "Curve through the points",
        "The curve that fits each set of points best",
        K::Choice {
            choices: &[("", "None"), ("linear", "Straight line"), ("exponential", "Exponential"), ("logarithmic", "Logarithmic"), ("polynomial", "Polynomial")],
            default: "",
        },
        M::Specific("regression"),
    )
    .for_types(&SCATTER_TYPES),
    opt("scatter.trend_order", C::Scatter, "Trend line", "Polynomial order", "From 1 to 6", K::Number { min: 1.0, max: 6.0, step: 1.0, digits: 0, default: 2.0 }, M::Specific("regression_order"))
        .for_types(&SCATTER_TYPES),
    opt("scatter.trend_formula", C::Scatter, "Trend line", "Write the formula", "At the end of the curve", K::Toggle { default: false }, M::Specific("regression_label_show"))
        .for_types(&SCATTER_TYPES),
    opt(ID_FROM_ZERO, C::Scatter, "Scales", "Start the scales at zero", "Otherwise each scale fits the points", K::Toggle { default: false }, M::Handled).for_types(&SCATTER_TYPES),
    opt(ID_HISTOGRAMS, C::Scatter, "Around the plot", "Histograms", "Of the points, above the plot and to its right", K::Toggle { default: false }, M::Handled).for_types(&SCATTER_TYPES),
    opt(ID_CONTOURS, C::Scatter, "Around the plot", "Density contours", "Lines round where the points are thickest", K::Toggle { default: false }, M::Handled).for_types(&SCATTER_TYPES),
    // --- The dial of a gauge ---
    opt("gauge.min", C::Gauge, "Scale", "Smallest value", "Empty is 0", K::OptionalNumber { digits: 2 }, M::Specific("min")).for_types(&GAUGE_TYPES),
    opt("gauge.max", C::Gauge, "Scale", "Largest value", "Empty is 100", K::OptionalNumber { digits: 2 }, M::Specific("max")).for_types(&GAUGE_TYPES),
    opt("gauge.start", C::Gauge, "Scale", "Start angle", "Degrees clockwise from the top; 225 is the lower left", K::Number { min: -360.0, max: 360.0, step: 5.0, digits: 0, default: 225.0 }, M::Specific("start_angle"))
        .for_types(&GAUGE_TYPES),
    opt("gauge.sweep", C::Gauge, "Scale", "Sweep", "How far round the dial the scale goes, in degrees", K::Number { min: 10.0, max: 360.0, step: 5.0, digits: 0, default: 270.0 }, M::Specific("sweep_angle"))
        .for_types(&GAUGE_TYPES),
    opt("gauge.ticks", C::Gauge, "Scale", "Divisions", "How many parts the scale is divided into", K::Number { min: 1.0, max: 20.0, step: 1.0, digits: 0, default: 5.0 }, M::Specific("split_number"))
        .for_types(&GAUGE_TYPES),
    opt("gauge.axis_labels", C::Gauge, "Scale", "Show the ends of the scale", "", K::Toggle { default: true }, M::Specific("show_axis_label")).for_types(&GAUGE_TYPES),
    opt("gauge.arc", C::Gauge, "Dial", "Arc width", "Points", K::Number { min: 2.0, max: 80.0, step: 1.0, digits: 0, default: 15.0 }, M::Specific("arc_width")).for_types(&GAUGE_TYPES),
    opt("gauge.background", C::Gauge, "Dial", "Unfilled arc colour", "", K::Color, M::Specific("background_arc_color")).for_types(&GAUGE_TYPES),
    opt("gauge.radius", C::Gauge, "Dial", "Outer radius", "Points; empty is as large as fits", K::OptionalNumber { digits: 0 }, M::Specific("radius")).for_types(&GAUGE_TYPES),
    opt("gauge.pointer", C::Gauge, "Dial", "Show the pointer", "", K::Toggle { default: true }, M::Specific("show_pointer")).for_types(&GAUGE_TYPES),
    opt("gauge.rings", C::Gauge, "Dial", "A ring for each value", "Several values are rings, one inside the other, instead of pointers on one dial", K::Toggle { default: false }, M::Specific("multi_ring"))
        .for_types(&GAUGE_TYPES),
    opt("gauge.value_text", C::Gauge, "Dial", "Value text", "{c} is the number, as in {c} km/h", K::Text, M::Specific("value_formatter")).for_types(&GAUGE_TYPES),
    opt(ID_SEGMENTS, C::Gauge, "Segments", "Segments", "", K::Segments, M::Handled).for_types(&GAUGE_TYPES),
    // --- The labels of a pie ---
    opt("pie.labels.show", C::DataLabels, "Labels", "Show the labels", "", K::Toggle { default: true }, M::PieLabels).for_types(&[ChartTypeV1::Pie]),
    opt(
        "pie.labels.text",
        C::DataLabels,
        "Labels",
        "Text",
        "",
        K::Choice { choices: PIE_LABEL_TEXTS, default: "{a}: {d}" },
        M::Chart("series_label_formatter"),
    )
    .for_types(&[ChartTypeV1::Pie]),
    opt(
        "pie.labels.position",
        C::DataLabels,
        "Labels",
        "Position",
        "Rings inside the outer one are always labelled on their slices",
        K::Choice { choices: &[("outside", "Outside"), ("inside", "Inside")], default: "outside" },
        M::Specific("series_label_position"),
    )
    .for_types(&[ChartTypeV1::Pie]),
    opt(
        "pie.labels.min_angle",
        C::DataLabels,
        "Labels",
        "Hide labels on thin slices",
        "Slices narrower than this many degrees are not labelled",
        K::Number { min: 0.0, max: 90.0, step: 1.0, digits: 0, default: 0.0 },
        M::Specific("min_show_label_angle"),
    )
    .for_types(&[ChartTypeV1::Pie]),
];

/// What a slice's label says, as the library writes it: `{a}` is the name, `{c}` the value and `{d}`
/// the share of the whole.
const PIE_LABEL_TEXTS: &[(&str, &str)] = &[
    ("{a}: {d}", "Name and share"),
    ("{a}", "Name"),
    ("{d}", "Share"),
    ("{c}", "Value"),
    ("{a}: {c}", "Name and value"),
    ("{a}: {c} ({d})", "Name, value and share"),
    // The library writes these with a separator between thousands and without decimals.
    ("{t}", "Value, thousands separated, whole"),
    ("{a}: {t}", "Name and value, thousands separated, whole"),
];

/// Makes an option of a series: how its lines are drawn.
const fn series_opt(
    id: &'static str,
    group: &'static str,
    label: &'static str,
    hint: &'static str,
    kind: StyleKind,
    maps: Maps,
) -> StyleOption {
    StyleOption { id, component: None, group, label, hint, kind, maps, family: None, types: &[] }
}

const DASHES: &[(&str, &str)] = &[("", "Solid"), ("6,4", "Dashed"), ("2,3", "Dotted"), ("8,3,2,3", "Dash and dot")];
const STEPS: &[(&str, &str)] = &[("", "None"), ("start", "Step at start"), ("middle", "Step in middle"), ("end", "Step at end")];
const MARKERS: &[(&str, &str)] = &[
    ("circle", "Circle"),
    ("rect", "Square"),
    ("triangle", "Triangle"),
    ("diamond", "Diamond"),
    ("none", "None"),
];

/// What a series lets the user change about how its lines are drawn, in the order they are shown.
/// The colour of the line is the series' own field, not one of these.
pub(crate) static SERIES_OPTIONS: &[StyleOption] = &[
    series_opt("series.dash", "Line", "Line style", "", K::Choice { choices: DASHES, default: "" }, M::Series("stroke_dash_array")),
    series_opt("series.smooth", "Line", "Smooth curve", "Round the corners between points", K::Toggle { default: false }, M::Series("smooth")),
    series_opt("series.step", "Line", "Steps", "Hold each value until the next point", K::Choice { choices: STEPS, default: "" }, M::Series("step")),
    series_opt("series.fill", "Line", "Fill area", "Colour the area under the line", K::Toggle { default: false }, M::Series("fill")),
    // An area chart starts with its areas filled, so the default of the same setting is the other way round.
    series_opt("series.area_fill", "Line", "Fill area", "Colour the area under the line", K::Toggle { default: true }, M::Series("fill")),
    series_opt("series.marker", "Markers", "Shape", "", K::Choice { choices: MARKERS, default: "circle" }, M::Symbol("type")),
    series_opt("series.marker_size", "Markers", "Size", "", K::Number { min: 1.0, max: 20.0, step: 1.0, digits: 0, default: 3.0 }, M::Symbol("size")),
    series_opt("series.marker_color", "Markers", "Fill colour", "The chart's background when not set", K::Color, M::Symbol("color")),
    series_opt("series.mark_max", "Highlights", "Mark the highest point", "", K::Toggle { default: false }, M::MarkPoint("max")),
    series_opt("series.mark_min", "Highlights", "Mark the lowest point", "", K::Toggle { default: false }, M::MarkPoint("min")),
    series_opt("series.mark_average", "Highlights", "Line at the average", "", K::Toggle { default: false }, M::MarkLine("average")),
];

/// The colour an option has when the chart has not set it: the chart theme's, or for a marker the
/// chart's background. It is written the way the options are saved: `#rrggbb`, or `#rrggbbaa` when
/// see-through.
///
/// `theme` is the name of the chart's theme, and `background` the colour the user put behind the
/// chart, if any. The library does not list these values in its schema, but its themes hold them.
pub(crate) fn default_color(id: &str, theme: &str, background: Option<&str>) -> Option<String> {
    let theme = charts_rs::get_theme(theme);
    let color = match id {
        "title.color" => theme.title.font.color,
        "subtitle.color" => theme.sub_title.font.color,
        "legend.color" => theme.legend.font.color,
        "x_axis.color" => theme.x_axis.font.color,
        "x_axis.line_color" => theme.x_axis.stroke_color,
        "y_axis.color" => theme.y_axis.font.color,
        "y_axis.line_color" => theme.y_axis.stroke_color,
        "grid.color" => theme.grid.stroke_color,
        "data_labels.color" => theme.series.label.font.color,
        // What the library gives a waterfall's bars: the first two colours of the theme, and a warm red.
        "bars.increase" => theme.series.colors.first().copied().unwrap_or_default(),
        "bars.total" => theme.series.colors.get(1).copied().unwrap_or_default(),
        "bars.decrease" => charts_rs::Color::from((238, 102, 102)),
        // What the library gives a gauge: a light grey arc, and the theme's colours for the pointer and segments.
        "gauge.background" => charts_rs::Color::from((230, 230, 230)),
        // The library's own colours for the smallest and largest values of a heatmap.
        "heatmap.low" => charts_rs::Color::from((240, 217, 156)),
        "heatmap.high" => charts_rs::Color::from((191, 68, 76)),
        // The library fills the markers with the chart's background.
        "series.marker_color" => background.and_then(charts_rs::Color::parse).unwrap_or(theme.background_color),
        _ => return None,
    };
    Some(hex_of(color))
}

/// Returns the colour behind a chart that has none of its own: the theme's.
pub(crate) fn theme_background(theme: &str) -> String {
    hex_of(charts_rs::get_theme(theme).background_color)
}

/// Writes a colour as `#rrggbb`, with the opacity added when it is not full.
fn hex_of(color: charts_rs::Color) -> String {
    if color.a == 255 { color.hex() } else { format!("{}{:02X}", color.hex(), color.a) }
}

/// Returns the colour a theme gives the series or segment at a place in a list, as `#rrggbb`; the
/// colours start again at the first when there are more places than colours.
pub(crate) fn theme_series_color(theme: &str, index: usize) -> String {
    let colors = &charts_rs::get_theme(theme).series.colors;
    hex_of(colors.get(index % colors.len().max(1)).copied().unwrap_or_default())
}

/// Returns the name of the theme a chart's saved style chooses.
pub(crate) fn theme_of(style: &BTreeMap<String, Value>) -> &str {
    style.get("chart.theme").and_then(Value::as_str).filter(|name| THEMES.iter().any(|(known, _)| known == name)).unwrap_or("light")
}

/// Returns the options of a series, in the order they are shown.
pub(crate) fn series_options() -> impl Iterator<Item = &'static StyleOption> {
    SERIES_OPTIONS.iter()
}

/// Returns the options both axes have, as pairs of the X axis' and the Y axis'. Texts are left
/// out: a title written once for both axes would be the same on each.
pub(crate) fn shared_axis_options() -> Vec<(&'static StyleOption, &'static StyleOption)> {
    options_of(C::XAxis)
        .filter(|x| !matches!(x.kind, K::Text))
        .filter_map(|x| {
            let name = x.id.strip_prefix("x_axis.")?;
            let y = options_of(C::YAxis).find(|y| y.id.strip_prefix("y_axis.") == Some(name) && y.label == x.label && y.group == x.group)?;
            Some((x, y))
        })
        .collect()
}

/// What the id of a setting that both axes have starts with, when it is set for the axes together. It is
/// the base the axes' own settings override: an axis that has no value of its own takes this one.
pub(crate) const AXES_PREFIX: &str = "axes.";

/// A part of the chart that has settings of an axis, and where its value for one comes from. The axes
/// together are the base of the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AxisLevel {
    /// The axes together, which the others take a value from when they have none of their own.
    Axes,
    /// The axis along the categories.
    X,
    /// The axis along the values.
    Y,
    /// The second axis along the values.
    YRight,
    /// The scale of numbers along the bottom of a scatter chart.
    XValue,
}

/// The name of the part of the chart the user sees, in the list of parts of the chart.
fn axis_level_name(level: AxisLevel) -> &'static str {
    match level {
        AxisLevel::Axes => "Axes",
        AxisLevel::X => "X Axis",
        AxisLevel::Y => "Y Axis",
        AxisLevel::YRight => "Y Axis (Right)",
        AxisLevel::XValue => "X Axis",
    }
}

/// Returns the part of an option's id after the part it belongs to: `line_color` for `x_axis.line_color`.
fn axis_setting(id: &str) -> Option<&str> {
    id.strip_prefix("x_axis.").or_else(|| id.strip_prefix("y_axis."))
}

/// Whether a setting is one both axes have, as [`shared_axis_options`] lists them.
fn is_shared_axis_setting(name: &str) -> bool {
    shared_axis_options().iter().any(|(x, _)| x.id.strip_prefix("x_axis.") == Some(name))
}

/// Returns the id a setting of a part of the chart is saved under, for the id of the option the part
/// shows: the X or Y axis' own id, as the options table has it.
pub(crate) fn axis_key(level: AxisLevel, option_id: &str) -> String {
    match level {
        AxisLevel::Axes => format!("{AXES_PREFIX}{}", axis_setting(option_id).unwrap_or(option_id)),
        AxisLevel::X | AxisLevel::Y => option_id.to_string(),
        AxisLevel::YRight => right_id(option_id),
        AxisLevel::XValue => x_value_id(option_id),
    }
}

/// Where the value a setting is shown with comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// The part has a value of its own.
    Own,
    /// The part has none, and takes the value of the part it is under, which is named.
    From(String),
    /// Nothing sets it, so it is the theme's.
    ThemeDefault,
}

/// The value a setting has in a part of the chart, where it comes from, and who may change it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Resolution {
    /// The saved value the part is drawn with, or none when it is the theme's.
    pub(crate) value: Option<Value>,
    /// Where it comes from.
    pub(crate) origin: Origin,
    /// The parts under this one that may set it themselves, which are named.
    pub(crate) overridable_by: Vec<String>,
}

impl Resolution {
    /// The line that tells the user where the value comes from: none when it is the part's own and
    /// nothing under it can change it.
    pub(crate) fn status(&self) -> Option<String> {
        match &self.origin {
            Origin::From(base) => Some(format!("Set by {base}")),
            Origin::ThemeDefault => Some("Theme default".to_string()),
            Origin::Own if self.overridable_by.is_empty() => None,
            Origin::Own => Some(format!("Can be overridden by {}", self.overridable_by.join(" and "))),
        }
    }

    /// Whether the part has a value of its own, which the user can take away.
    pub(crate) fn is_own(&self) -> bool {
        self.origin == Origin::Own
    }
}

/// Resolves a setting through a stack of parts of the chart, from the base to the one the panel is for.
/// Each layer has the name the user sees for it and the value it holds, if any. The part at `level` has
/// the value of its own if it holds one; otherwise it takes the nearest one above it; otherwise the theme's.
/// `below` names the parts under it that may set the value themselves.
pub(crate) fn resolve_values(layers: &[(String, Option<Value>)], level: usize, below: &[String]) -> Resolution {
    let overridable_by = below.to_vec();
    if let Some(Some(value)) = layers.get(level).map(|(_, value)| value) {
        return Resolution { value: Some(value.clone()), origin: Origin::Own, overridable_by };
    }
    match layers[..level.min(layers.len())].iter().rev().find_map(|(name, value)| value.as_ref().map(|value| (name, value))) {
        Some((name, value)) => Resolution { value: Some(value.clone()), origin: Origin::From(name.clone()), overridable_by },
        None => Resolution { value: None, origin: Origin::ThemeDefault, overridable_by },
    }
}

/// What a setting goes back to when the value of the part at `level` is taken away.
pub(crate) fn fallback_origin(layers: &[(String, Option<Value>)], level: usize) -> Origin {
    let mut without = layers.to_vec();
    if let Some(layer) = without.get_mut(level) {
        layer.1 = None;
    }
    resolve_values(&without, level, &[]).origin
}

/// The layers of an axis' setting, from the axes together to the axis, as [`resolve_values`] takes them.
pub(crate) fn axis_layers(style: &BTreeMap<String, Value>, level: AxisLevel, option_id: &str) -> (Vec<(String, Option<Value>)>, usize) {
    let shared = axis_setting(option_id).is_some_and(is_shared_axis_setting);
    let mut layers = Vec::new();
    if shared || level == AxisLevel::Axes {
        layers.push((axis_level_name(AxisLevel::Axes).to_string(), style.get(&axis_key(AxisLevel::Axes, option_id)).cloned()));
    }
    if level == AxisLevel::Axes {
        return (layers, 0);
    }
    layers.push((axis_level_name(level).to_string(), style.get(&axis_key(level, option_id)).cloned()));
    let at = layers.len() - 1;
    (layers, at)
}

/// Resolves a setting of the axes, or of one axis, from the saved style: the value of its own, or else
/// that of the axes together, or else the theme's. `children` are the parts that are under the axes
/// together and may set it themselves, named for the user.
pub(crate) fn resolve_axis(style: &BTreeMap<String, Value>, level: AxisLevel, option_id: &str, children: &[&'static str]) -> Resolution {
    let (layers, at) = axis_layers(style, level, option_id);
    let shared = axis_setting(option_id).is_some_and(is_shared_axis_setting);
    let below: Vec<String> = if level == AxisLevel::Axes && shared { children.iter().map(|name| name.to_string()).collect() } else { Vec::new() };
    resolve_values(&layers, at, &below)
}

/// Saves a value for a part of the chart exactly as chosen, even when it equals the default: the theme
/// may change, and the value the user chose then stays. `None` takes it away.
pub(crate) fn set_explicit(style: &mut BTreeMap<String, Value>, key: &str, value: Option<Value>) {
    match value {
        Some(value) => {
            style.insert(key.to_string(), value);
        }
        None => {
            style.remove(key);
        }
    }
}

/// Returns the style with what the axes have together filled in for each axis that has no value of its
/// own, so that the chart is given the value the user is shown rather than the theme's.
pub(crate) fn with_axes_inherited(style: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    let mut filled = style.clone();
    for (id, value) in style {
        let Some(name) = id.strip_prefix(AXES_PREFIX) else { continue };
        if !is_shared_axis_setting(name) {
            continue;
        }
        for level in [AxisLevel::X, AxisLevel::Y, AxisLevel::YRight, AxisLevel::XValue] {
            let prefix = if level == AxisLevel::X { "x_axis" } else { "y_axis" };
            filled.entry(axis_key(level, &format!("{prefix}.{name}"))).or_insert_with(|| value.clone());
        }
    }
    filled
}

/// Returns the id of the Y axis option that goes with an X axis option both axes have.
pub(crate) fn y_axis_twin(x_id: &str) -> Option<&'static str> {
    shared_axis_options().into_iter().find(|(x, _)| x.id == x_id).map(|(_, y)| y.id)
}

/// What the id of a setting of the right value axis starts with. Each has the id of the left axis'
/// setting it is the twin of, after this instead of `y_axis.`.
pub(crate) const RIGHT_PREFIX: &str = "y_axis_right.";

/// Returns the id the right axis saves a setting under, for the id of the left axis' one.
pub(crate) fn right_id(left_id: &str) -> String {
    format!("{RIGHT_PREFIX}{}", left_id.strip_prefix("y_axis.").unwrap_or(left_id))
}

/// Returns the options of the right value axis. They are those of the left, with the id of the left
/// ones as their names; the right axis keeps its own values under [`right_id`]. Whether the axis is
/// shown is left out: the library hides the value axes together.
pub(crate) fn right_axis_options() -> impl Iterator<Item = &'static StyleOption> {
    options_of(C::YAxis).filter(|option| option.id != "y_axis.show")
}

/// Saves a setting of the right axis, taking it out when it is the default.
pub(crate) fn set_right(style: &mut BTreeMap<String, Value>, left_id: &str, value: Option<Value>) {
    let key = right_id(left_id);
    match (option(left_id), value) {
        (Some(option), Some(value)) if !is_default(option, &value) => {
            style.insert(key, value);
        }
        _ => {
            style.remove(&key);
        }
    }
}

/// What the id of a setting of the scale along the bottom of a scatter chart starts with: it is a
/// scale of numbers like the one up the side, so it has the settings of the value axis, kept apart.
pub(crate) const X_VALUE_PREFIX: &str = "x_value.";

/// Returns the id the scale along the bottom of a scatter chart saves a setting under, for the id of
/// the value axis' one.
pub(crate) fn x_value_id(left_id: &str) -> String {
    format!("{X_VALUE_PREFIX}{}", left_id.strip_prefix("y_axis.").unwrap_or(left_id))
}

/// Saves a setting of the scale along the bottom of a scatter chart, taking it out when it is the default.
pub(crate) fn set_x_value(style: &mut BTreeMap<String, Value>, left_id: &str, value: Option<Value>) {
    let key = x_value_id(left_id);
    match (option(left_id), value) {
        (Some(option), Some(value)) if !is_default(option, &value) => {
            style.insert(key, value);
        }
        _ => {
            style.remove(&key);
        }
    }
}

/// Returns the saved values of the scale along the bottom of a scatter chart under the ids of the
/// value axis' ones, for the panel that shows them.
pub(crate) fn x_value_values(style: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    right_axis_options().filter_map(|option| style.get(&x_value_id(option.id)).map(|value| (option.id.to_string(), value.clone()))).collect()
}

/// Returns the saved values of the right axis under the ids of the left ones, for the panel that
/// shows them.
pub(crate) fn right_values(style: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    right_axis_options().filter_map(|option| style.get(&right_id(option.id)).map(|value| (option.id.to_string(), value.clone()))).collect()
}

/// Returns what a series is drawn with: the chart's defaults for series, with the series' own
/// values over them.
pub(crate) fn series_style_over(defaults: &BTreeMap<String, Value>, own: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    let mut merged = defaults.clone();
    merged.extend(own.iter().map(|(id, value)| (id.clone(), value.clone())));
    merged
}

/// Saves a series' or an entry's own value of an option exactly as chosen, even when it is what the part
/// above it has or what the option's default is: the user chose it, and the part above may change. `None`
/// takes it away, so the part goes back to what it inherits.
pub(crate) fn set_series_override(own: &mut BTreeMap<String, Value>, id: &str, value: Option<Value>) {
    if option(id).is_none() {
        return;
    }
    set_explicit(own, id, value);
}

/// Turns the values a series saved into the options the library is given for each of its lines. A
/// value of the wrong kind, or for an option that is not known, is left out.
pub(crate) fn apply_series(chart_type: ChartTypeV1, style: &BTreeMap<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    let mut symbol = Map::new();
    let mut points = Vec::new();
    let mut lines = Vec::new();
    for option in SERIES_OPTIONS.iter().filter(|option| series_option_applies(option, chart_type)) {
        let Some(value) = style.get(option.id) else { continue };
        match (option.maps, option.kind, value) {
            (M::Series(key), kind, value) => {
                if let Some(value) = library_value(kind, value) {
                    out.insert(key.to_string(), value);
                }
            }
            (M::Symbol(key), kind, value) => {
                // The library writes "none" as a type, which is not an empty choice.
                let value = match (kind, value) {
                    (K::Choice { .. }, Value::String(text)) if text == "none" => Some(Value::from("none")),
                    _ => library_value(kind, value),
                };
                if let Some(value) = value {
                    symbol.insert(key.to_string(), value);
                }
            }
            (M::MarkPoint(category), K::Toggle { .. }, Value::Bool(true)) => points.push(serde_json::json!({ "category": category })),
            (M::MarkLine(category), K::Toggle { .. }, Value::Bool(true)) => lines.push(serde_json::json!({ "category": category })),
            _ => {}
        }
    }
    if !symbol.is_empty() {
        out.insert("symbol".to_string(), Value::Object(symbol));
    }
    if !points.is_empty() {
        out.insert("mark_points".to_string(), Value::Array(points));
    }
    if !lines.is_empty() {
        out.insert("mark_lines".to_string(), Value::Array(lines));
    }
    out
}

/// Returns the options of a part of the chart, in the order they are shown.
pub(crate) fn options_of(component: ChartComponentV1) -> impl Iterator<Item = &'static StyleOption> {
    OPTIONS.iter().filter(move |option| option.component == Some(component))
}

/// Takes the saved values of the options of some parts of a chart out of `style`, so they go back
/// to their defaults. Returns whether there was anything to take out.
pub(crate) fn reset_components(style: &mut BTreeMap<String, Value>, components: &[ChartComponentV1]) -> bool {
    let before = style.len();
    style.retain(|id, _| {
        // What the axes have together belongs to all the axes: it goes when they all do.
        if id.starts_with(AXES_PREFIX) {
            return !(components.contains(&C::XAxis) && components.contains(&C::YAxis));
        }
        let component = if id.starts_with(RIGHT_PREFIX) {
            Some(C::YAxisRight)
        } else if id.starts_with(X_VALUE_PREFIX) {
            Some(C::XValueAxis)
        } else {
            option(id).and_then(|option| option.component)
        };
        !component.is_some_and(|component| components.contains(&component))
    });
    style.len() != before
}

/// Returns the options of a part of a chart of one type: those of the part that the type has.
pub(crate) fn options_for(component: ChartComponentV1, chart_type: ChartTypeV1) -> impl Iterator<Item = &'static StyleOption> {
    options_of(component).filter(move |option| option.applies_to(chart_type))
}

/// Returns the options of the chart as a whole for a chart of one type.
pub(crate) fn chart_options_for(chart_type: ChartTypeV1) -> impl Iterator<Item = &'static StyleOption> {
    chart_options().filter(move |option| option.applies_to(chart_type))
}

/// Returns the options every series of a chart of one type has, for how its lines are drawn. A
/// round chart has none: all a slice has of its own is a colour; a bar has only its highlights.
pub(crate) fn series_options_for(chart_type: ChartTypeV1) -> Vec<&'static StyleOption> {
    SERIES_OPTIONS.iter().filter(|option| series_option_applies(option, chart_type)).collect()
}

/// Whether a chart of one type has a series option. How a line is drawn, and its markers, are for
/// line charts; the library marks the highest and lowest points and the average on lines and on
/// vertical bars; and a pie, a horizontal bar and the rest have none.
fn series_option_applies(option: &StyleOption, chart_type: ChartTypeV1) -> bool {
    // Filling the area is on or off to begin with by the type of chart, so each has its own setting for it.
    if option.id == "series.fill" {
        return chart_type == ChartTypeV1::Line;
    }
    if option.id == "series.area_fill" {
        return matches!(chart_type, ChartTypeV1::Area | ChartTypeV1::Radar);
    }
    match option.group {
        "Highlights" => matches!(chart_type, ChartTypeV1::Line | ChartTypeV1::Area | ChartTypeV1::Bar),
        // The points of a scatter chart have the markers of a line.
        "Markers" => matches!(chart_type, ChartTypeV1::Line | ChartTypeV1::Area | ChartTypeV1::Scatter),
        _ => matches!(chart_type, ChartTypeV1::Line | ChartTypeV1::Area),
    }
}

/// Returns the options of the lines that the chart keeps for all of them, for a chart of one type.
pub(crate) fn series_wide_options_for(chart_type: ChartTypeV1) -> Vec<&'static StyleOption> {
    series_wide_options().filter(|option| option.applies_to(chart_type)).collect()
}

/// Returns the options of the chart as a whole, in the order they are shown.
pub(crate) fn chart_options() -> impl Iterator<Item = &'static StyleOption> {
    OPTIONS.iter().filter(|option| option.component.is_none() && option.id != ID_SERIES_WIDTH)
}

/// Returns the options about lines that are saved with the chart, since the library has them once
/// for all lines. They are shown with the settings every series has.
pub(crate) fn series_wide_options() -> impl Iterator<Item = &'static StyleOption> {
    OPTIONS.iter().filter(|option| option.id == ID_SERIES_WIDTH)
}

/// Finds an option by its id.
pub(crate) fn option(id: &str) -> Option<&'static StyleOption> {
    OPTIONS.iter().chain(SERIES_OPTIONS).find(|option| option.id == id)
}

/// Returns the saved value of an option, or `None` when it is the default.
pub(crate) fn is_default(option: &StyleOption, value: &Value) -> bool {
    match (option.kind, value) {
        (K::Toggle { default }, Value::Bool(value)) => *value == default,
        (K::Choice { default, .. }, Value::String(value)) => value == default,
        (K::Number { default, .. }, Value::Number(value)) => value.as_f64().is_some_and(|value| (value - default).abs() < 1e-9),
        (K::Text, Value::String(value)) => value.is_empty(),
        (K::Color, Value::String(value)) => value.is_empty(),
        (K::Segments, Value::Array(list)) => list.is_empty(),
        _ => false,
    }
}

/// Writes a number the way the library wants it: a whole number with no digits.
fn number(value: f64, digits: u32) -> Value {
    if digits == 0 { Value::from(value.round() as i64) } else { Number::from_f64(value).map_or(Value::Null, Value::Number) }
}

/// Saves a value of an option in a chart's style, or takes it out when there is none or it is the
/// default, so only what differs from the default is kept.
pub(crate) fn set(style: &mut BTreeMap<String, Value>, id: &str, value: Option<Value>) {
    match (option(id), value) {
        (Some(option), Some(value)) if !is_default(option, &value) => {
            style.insert(id.to_string(), value);
        }
        _ => {
            style.remove(id);
        }
    }
}

/// What a pie is asked for when the user has set nothing. The library's own default is a donut that
/// reaches out as far as its values, so a whole, flat pie that fills its frame has to be asked for.
pub(crate) fn pie_defaults() -> Map<String, Value> {
    let mut defaults = Map::new();
    defaults.insert("rose_type".to_string(), Value::Bool(false));
    defaults.insert("inner_radius".to_string(), Value::from(0));
    // The library keeps the pie within its frame, so a radius larger than any frame is "as large as fits".
    defaults.insert("radius".to_string(), Value::from(5000));
    defaults
}

/// What a chart's saved style gives the library.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LibraryStyle {
    /// Options of the chart, by the library's name.
    pub(crate) chart: Map<String, Value>,
    /// Options of the first value axis, by the library's name.
    pub(crate) y_axis: Map<String, Value>,
    /// Options of the second value axis, on the right, by the library's name.
    pub(crate) y_axis_right: Map<String, Value>,
    /// Options of the scale of numbers along the bottom of a scatter chart, by the library's name.
    pub(crate) x_value_axis: Map<String, Value>,
    /// Options of the chart type's own (a pie's hole, a bar's corners), by the library's name.
    pub(crate) specific: Map<String, Value>,
    /// Whether each point shows its value.
    pub(crate) data_labels: bool,
}

/// Turns the values a chart saved into the options the library is given. A value of the wrong kind,
/// or for an option that is not known, is left out.
pub(crate) fn apply(chart_type: ChartTypeV1, style: &BTreeMap<String, Value>) -> LibraryStyle {
    let mut out = LibraryStyle::default();
    // The axes have a base that each axis takes its value from when it has none of its own.
    let style = &with_axes_inherited(style);
    for (id, value) in style {
        if let Some(rest) = id.strip_prefix(X_VALUE_PREFIX) {
            if chart_type != ChartTypeV1::Scatter {
                continue;
            }
            // The library writes the title of that scale from the chart's own option, not from the scale's.
            if rest == "title" {
                if let Some(title) = value.as_str().filter(|title| !title.is_empty()) {
                    out.chart.insert("x_axis_title".to_string(), Value::from(title));
                }
                continue;
            }
            // The scale along the bottom of a scatter chart has the options of a value axis.
            if let Some(option) = option(&format!("y_axis.{rest}"))
                && let M::YAxis(key) = option.maps
                && let Some(value) = library_value(option.kind, value)
            {
                out.x_value_axis.insert(key.to_string(), value);
            }
            continue;
        }
        if let Some(rest) = id.strip_prefix(RIGHT_PREFIX) {
            if !matches!(chart_type.family(), ChartFamilyV1::Axis) || chart_type == ChartTypeV1::Scatter {
                continue;
            }
            // The right axis has the options of the left, saved under ids of its own.
            if let Some(option) = option(&format!("y_axis.{rest}"))
                && let M::YAxis(key) = option.maps
                && let Some(value) = library_value(option.kind, value)
            {
                out.y_axis_right.insert(key.to_string(), value);
            }
            continue;
        }
        // What a type does not have is left off, though it may have been set when the chart was of another type.
        let Some(option) = option(id).filter(|option| option.applies_to(chart_type)) else { continue };
        match (option.maps, option.kind, value) {
            (M::Handled, _, _) => {}
            (M::Specific(key), kind, value) => {
                if let Some(value) = library_value(kind, value) {
                    out.specific.insert(key.to_string(), value);
                }
            }
            (M::PieLabels, K::Toggle { .. }, Value::Bool(false)) => {
                // No slice is as wide as more than a whole turn, so none is labelled.
                out.specific.insert("min_show_label_angle".to_string(), Value::from(361));
            }
            (M::Chart(key), kind, value) => {
                if let Some(value) = library_value(kind, value) {
                    out.chart.insert(key.to_string(), value);
                }
            }
            (M::YAxis(key), kind, value) => {
                if let Some(value) = library_value(kind, value) {
                    out.y_axis.insert(key.to_string(), value);
                }
            }
            (M::Weight(key), K::Toggle { .. }, Value::Bool(bold)) => {
                out.chart.insert(key.to_string(), Value::from(if *bold { "bold" } else { "normal" }));
            }
            (M::Margin(key), K::Number { min, max, .. }, Value::Number(size)) => {
                if let Some(size) = size.as_f64() {
                    out.chart.insert(key.to_string(), number(size.clamp(min, max), 0));
                }
            }
            (M::Degrees(key), K::Number { .. }, Value::Number(degrees)) => {
                if let Some(degrees) = degrees.as_f64() {
                    out.chart.insert(key.to_string(), number(degrees.to_radians(), 4));
                }
            }
            (M::NotHidden(key), K::Toggle { .. }, Value::Bool(shown)) => {
                out.chart.insert(key.to_string(), Value::Bool(!shown));
            }
            (M::GridVisible, K::Toggle { .. }, Value::Bool(false)) => {
                // The library draws the grid with the colour it is given, so an invisible one is none.
                out.chart.insert("grid_stroke_color".to_string(), Value::from("transparent"));
            }
            (M::DataLabels, K::Toggle { .. }, Value::Bool(show)) => out.data_labels = *show,
            // A series' options are applied to its own lines, with `apply_series`.
            _ => {}
        }
    }
    // Where the segments of a gauge start, and their colours: the library takes the numbers and the
    // colours as two lists, and a colour not chosen is the theme's for the place of the segment.
    if chart_type == ChartTypeV1::Gauge
        && let Some(saved) = style.get(ID_SEGMENTS)
    {
        // The library counts colours from the first segment it draws, so it is given only the segments that
        // show on the scale.
        let segments = drawn_segments(&read_segments(saved), theme_of(style));
        let (low, high) = gauge_scale(style);
        let shown = visible_segments(&segments, low, high);
        if shown.len() > 1 {
            let ends: Vec<Value> = segments[shown.start + 1..shown.end].iter().filter_map(|segment| segment.start).map(|start| number(start, 6)).collect();
            let colors: Vec<Value> = segments[shown].iter().filter_map(|segment| segment.color.clone()).map(Value::from).collect();
            out.specific.insert("thresholds".to_string(), Value::Array(ends));
            out.specific.insert("colors".to_string(), Value::Array(colors));
        }
    }
    // A radar chart's shapes are filled, and how solid is one value for the whole chart; it is always given, so what is
    // drawn is what the panel says. A series says otherwise for itself.
    if chart_type == ChartTypeV1::Radar {
        let percent = style.get("radar.opacity").and_then(Value::as_f64).filter(|percent| percent.is_finite()).unwrap_or(20.0).clamp(0.0, 100.0);
        out.chart.insert("series_fill".to_string(), Value::Bool(true));
        out.chart.insert("series_fill_opacity".to_string(), number(percent / 100.0, 2));
    }
    // A heatmap's scale and cell shape go in the one object the library keeps them in.
    if chart_type == ChartTypeV1::Heatmap {
        let mut scale = Map::new();
        for (id, key) in [("heatmap.low", "min_color"), ("heatmap.high", "max_color")] {
            if let Some(color) = style.get(id).and_then(Value::as_str).filter(|color| !color.is_empty()) {
                scale.insert(key.to_string(), Value::from(color));
            }
        }
        for (id, key, digits) in [("heatmap.steps", "steps", 0), ("heatmap.min", "min", 2), ("heatmap.max", "max", 2)] {
            if let Some(value) = style.get(id).and_then(Value::as_f64).filter(|value| value.is_finite()) {
                scale.insert(key.to_string(), number(value, digits));
            }
        }
        if let Some(symbol) = style.get("heatmap.symbol").and_then(Value::as_str).filter(|symbol| *symbol == "circle") {
            scale.insert("symbol".to_string(), Value::from(symbol));
        }
        if !scale.is_empty() {
            out.specific.insert("series".to_string(), Value::Object(scale));
        }
    }
    // The range a histogram counts over is the library's own range for the numbers along the bottom.
    if chart_type == ChartTypeV1::Histogram {
        for (id, key) in [("bins.from", "x_axis_min"), ("bins.to", "x_axis_max")] {
            if let Some(value) = style.get(id).and_then(Value::as_f64).filter(|value| value.is_finite()) {
                out.chart.insert(key.to_string(), number(value, 4));
            }
        }
    }
    // An area chart is the library's line chart with the areas filled, and how solid they are is one value for the
    // whole chart. Both are always given, so what is drawn is what the panel says; a series says otherwise for itself.
    if chart_type == ChartTypeV1::Area {
        out.chart.insert("series_fill".to_string(), Value::Bool(true));
        let percent = style.get("areas.opacity").and_then(Value::as_f64).filter(|percent| percent.is_finite()).unwrap_or(50.0).clamp(5.0, 100.0);
        out.chart.insert("series_fill_opacity".to_string(), number(percent / 100.0, 2));
    }
    // The histograms beside a scatter plot and the contours under its points are objects of the library, which
    // have settings of their own that are left as they are: here they are on or off.
    if chart_type == ChartTypeV1::Scatter {
        if style.get(ID_HISTOGRAMS).and_then(Value::as_bool) == Some(true) {
            out.specific.insert("marginal".to_string(), Value::Object(Map::new()));
        }
        if style.get(ID_CONTOURS).and_then(Value::as_bool) == Some(true) {
            out.specific.insert("contour".to_string(), Value::Object(Map::new()));
        }
    }
    // How the bars of a waterfall are joined, and how wide they are: the library has a switch, a dash
    // pattern and a share where there are choices and a percentage here.
    if chart_type == ChartTypeV1::Waterfall {
        match style.get(ID_CONNECTORS).and_then(Value::as_str) {
            Some("none") => {
                out.specific.insert("connector_line_show".to_string(), Value::Bool(false));
            }
            // An empty pattern is a solid line; with none the library draws dashes.
            Some("solid") => {
                out.specific.insert("connector_line_dash_array".to_string(), Value::from(""));
            }
            _ => {}
        }
        if let Some(percent) = style.get("bars.waterfall.width").and_then(Value::as_f64) {
            out.specific.insert("bar_width_ratio".to_string(), number(percent.clamp(10.0, 100.0) / 100.0, 2));
        }
    }
    out
}

/// Returns the library's form of a value for an option of a kind, or `None` when the value does not
/// fit the kind or says nothing.
fn library_value(kind: StyleKind, value: &Value) -> Option<Value> {
    match (kind, value) {
        (K::Toggle { .. }, Value::Bool(value)) => Some(Value::Bool(*value)),
        (K::Text, Value::String(text)) | (K::Color, Value::String(text)) => (!text.is_empty()).then(|| Value::from(text.as_str())),
        (K::Choice { choices, .. }, Value::String(value)) => {
            // The solid line has an empty value, which the library takes as no dashes: it is left out.
            (!value.is_empty() && choices.iter().any(|(known, _)| known == value)).then(|| Value::from(value.as_str()))
        }
        (K::Number { min, max, digits, .. }, Value::Number(value)) => value.as_f64().map(|value| number(value.clamp(min, max), digits)),
        (K::OptionalNumber { digits }, Value::Number(value)) => value.as_f64().map(|value| number(value, digits)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn style(pairs: &[(&str, Value)]) -> BTreeMap<String, Value> {
        pairs.iter().map(|(id, value)| (id.to_string(), value.clone())).collect()
    }

    #[test]
    fn every_option_has_a_unique_id_and_the_parts_with_settings_are_the_ones_listed() {
        let mut ids: Vec<&str> = OPTIONS.iter().map(|option| option.id).collect();
        ids.sort_unstable();
        let count = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), count, "an id is used twice");
        for component in [C::Title, C::Legend, C::XAxis, C::YAxis, C::Grid, C::DataLabels] {
            assert!(options_of(component).count() > 0, "{component:?} has no options");
        }
        assert_eq!(options_of(C::XAxis).filter(|option| option.group == "Labels").count(), 7);
        assert!(chart_options().count() >= 2, "the chart as a whole has a theme and padding");
    }

    #[test]
    fn resetting_a_part_takes_out_its_options_and_no_others() {
        let mut style = BTreeMap::new();
        set(&mut style, "title.size", Some(Value::from(30.0)));
        set(&mut style, "grid.show", Some(Value::Bool(false)));
        set(&mut style, "x_axis.show", Some(Value::Bool(false)));
        set(&mut style, "y_axis.show", Some(Value::Bool(false)));
        assert!(reset_components(&mut style, &[C::XAxis, C::YAxis]));
        assert_eq!(style.keys().map(String::as_str).collect::<Vec<_>>(), ["grid.show", "title.size"]);
        assert!(!reset_components(&mut style, &[C::XAxis]), "nothing was left to take out");
        assert!(reset_components(&mut style, &[C::Title]) && !style.contains_key("title.size"));
    }

    #[test]
    fn the_right_axis_keeps_its_own_values_under_ids_of_its_own_and_gives_the_library_its_own_options() {
        let mut style = BTreeMap::new();
        set(&mut style, "y_axis.size", Some(Value::from(20.0)));
        set_right(&mut style, "y_axis.size", Some(Value::from(9.0)));
        set_right(&mut style, "y_axis.title", Some(Value::from("Rate")));
        assert_eq!(right_id("y_axis.size"), "y_axis_right.size");
        let library = apply(ChartTypeV1::Line, &style);
        assert_eq!(library.y_axis.get("axis_font_size"), Some(&Value::from(20)), "the left axis is as it was");
        assert_eq!(library.y_axis_right.get("axis_font_size"), Some(&Value::from(9)));
        assert_eq!(library.y_axis_right.get("axis_title"), Some(&Value::from("Rate")));
        assert!(library.y_axis.get("axis_title").is_none());
        // The right values are shown under the left ids, the default is not saved, and show is not offered.
        assert_eq!(right_values(&style).get("y_axis.size"), Some(&Value::from(9.0)));
        set_right(&mut style, "y_axis.size", Some(Value::from(14.0)));
        assert!(!style.contains_key("y_axis_right.size"));
        assert!(right_axis_options().all(|option| option.id != "y_axis.show"));
        // Resetting the right axis takes its values and not the left's; resetting both takes all.
        assert!(reset_components(&mut style, &[C::YAxisRight]));
        assert!(style.contains_key("y_axis.size") && !style.contains_key("y_axis_right.title"));
        set_right(&mut style, "y_axis.title", Some(Value::from("Rate")));
        assert!(reset_components(&mut style, &[C::YAxis, C::YAxisRight]) && style.is_empty());
    }

    #[test]
    fn a_chart_offers_only_the_settings_its_type_has() {
        use ChartTypeV1::{Line, Pie};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        // The labels of a line chart are its data labels; those of a pie are the labels of its slices.
        let line = ids(options_for(C::DataLabels, Line).collect());
        let pie = ids(options_for(C::DataLabels, Pie).collect());
        assert!(line.contains(&ID_DATA_LABELS) && line.contains(&"data_labels.overlap") && !line.iter().any(|id| id.starts_with("pie.")));
        assert!(!pie.contains(&ID_DATA_LABELS) && !pie.contains(&"data_labels.overlap"));
        assert!(pie.contains(&"pie.labels.text") && pie.contains(&"pie.labels.show") && pie.contains(&"data_labels.size"), "the text of the labels is shared");
        // A pie has no line settings, and a line chart has no width for its slices.
        assert!(series_options_for(Pie).is_empty() && !series_options_for(Line).is_empty());
        assert!(series_wide_options_for(Pie).is_empty() && series_wide_options_for(Line).len() == 1);
        assert!(chart_options_for(Pie).all(|option| option.id != ID_SERIES_WIDTH));
        assert_eq!(options_of(C::Pie).count(), 7);
        // Every chart can list the same legend entry once, and it is off until it is asked for.
        for chart_type in [Line, Pie] {
            let legend = options_for(C::Legend, chart_type).find(|option| option.id == ID_LEGEND_UNIQUE).expect("the legend offers it");
            assert!(matches!(legend.kind, K::Toggle { default: false }));
        }
        assert!(options_for(C::Pie, Pie).any(|option| option.id == "pie.radius"), "a pie has an outer radius");
        // The labels of a pie are only for a pie, whichever part of the chart they are listed under.
        assert!(OPTIONS.iter().filter(|option| option.id.starts_with("pie.labels.")).all(|option| option.types == [ChartTypeV1::Pie]));
    }

    #[test]
    fn a_bar_chart_has_its_bars_and_the_highlights_of_a_line_and_a_horizontal_one_less() {
        use ChartTypeV1::{Bar, HorizontalBar, Line, Pie};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        let bars = |chart_type| ids(options_for(C::Bars, chart_type).collect());
        assert_eq!(bars(Bar), ["bars.stack", "bars.corner"]);
        assert_eq!(bars(HorizontalBar), ["bars.stack"], "the library rounds the corners of vertical bars only");
        assert!(bars(Line).is_empty() && bars(Pie).is_empty());
        // Where the value is written goes by the way the bar lies, and has the library's own default.
        let position = |chart_type| ids(options_for(C::DataLabels, chart_type).filter(|option| option.id.starts_with("bars.")).collect());
        assert_eq!(position(Bar), ["bars.labels.position"]);
        assert_eq!(position(HorizontalBar), ["bars.labels.position_h"]);
        // How a line is drawn is for lines; the points and the average marked on them are for bars as well.
        let series = |chart_type| series_options_for(chart_type).into_iter().map(|option| option.group).collect::<Vec<_>>();
        assert!(series(Line).contains(&"Line") && series(Line).contains(&"Markers") && series(Line).contains(&"Highlights"));
        assert!(series(Bar).iter().all(|group| *group == "Highlights") && !series(Bar).is_empty());
        assert!(series(HorizontalBar).is_empty() && series(Pie).is_empty());
        // Settings left from another type are not given to the library.
        let mut saved = BTreeMap::new();
        set(&mut saved, "bars.corner", Some(json!(6.0)));
        set(&mut saved, "bars.stack", Some(json!("stack")));
        set(&mut saved, "pie.hole", Some(json!(40.0)));
        assert_eq!(apply(Bar, &saved).specific.get("radius"), Some(&json!(6)));
        assert!(apply(Line, &saved).specific.is_empty() && apply(HorizontalBar, &saved).specific.is_empty());
        assert!(apply(Pie, &saved).specific.get("radius").is_none());
        assert_eq!(apply(Bar, &saved).specific.get("inner_radius"), None, "a bar chart has no hole");
        // Stacking is the chart's own; the library is told it by the series.
        assert!(apply(Bar, &saved).chart.is_empty());
        // The line settings a series had are not given to bars.
        let mut line = BTreeMap::new();
        set_series_override(&mut line, "series.smooth", Some(json!(true)));
        set_series_override(&mut line, "series.mark_max", Some(json!(true)));
        assert!(apply_series(Line, &line).contains_key("smooth"));
        assert!(!apply_series(Bar, &line).contains_key("smooth") && apply_series(Bar, &line).contains_key("mark_points"));
        assert!(apply_series(HorizontalBar, &line).is_empty());
    }

    #[test]
    fn a_waterfall_has_its_own_bars_and_leaves_off_what_belongs_to_a_legend_and_several_series() {
        use ChartTypeV1::{Bar, Line, Waterfall};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        assert_eq!(ids(options_for(C::Bars, Waterfall).collect()), ["bars.connectors", "bars.waterfall.width", "bars.increase", "bars.decrease", "bars.total"]);
        let labels = ids(options_for(C::DataLabels, Waterfall).collect());
        assert!(labels.contains(&"bars.waterfall.labels") && !labels.contains(&ID_DATA_LABELS) && !labels.contains(&"data_labels.overlap"));
        assert!(!ids(options_for(C::DataLabels, Bar).collect()).contains(&"bars.waterfall.labels"));
        // The order of the categories is for charts that may be sorted; a waterfall goes by its steps.
        assert!(options_for(C::XAxis, Line).any(|option| option.id == ID_X_SORT) && options_for(C::XAxis, Waterfall).all(|option| option.id != ID_X_SORT));
        assert!(series_options_for(Waterfall).is_empty() && series_wide_options_for(Waterfall).is_empty());
        assert!(options_for(C::Bars, Waterfall).all(|option| option.id != ID_STACKING));
        // What the user chose reaches the library: the lines between the bars, and the width as a share.
        let ask = |pairs: &[(&str, Value)]| apply(Waterfall, &style(pairs)).specific;
        assert_eq!(ask(&[(ID_CONNECTORS, json!("none"))]).get("connector_line_show"), Some(&json!(false)));
        assert_eq!(ask(&[(ID_CONNECTORS, json!("solid"))]).get("connector_line_dash_array"), Some(&json!("")), "an empty pattern is solid");
        assert!(ask(&[(ID_CONNECTORS, json!("dashed"))]).is_empty() && ask(&[]).is_empty(), "the library's own look is its default");
        assert_eq!(ask(&[("bars.waterfall.width", json!(40.0))]).get("bar_width_ratio"), Some(&json!(0.4)));
        assert_eq!(ask(&[("bars.increase", json!("#00aa00"))]).get("increase_color"), Some(&json!("#00aa00")));
        assert!(apply(Bar, &style(&[(ID_CONNECTORS, json!("none"))])).specific.is_empty(), "other charts have no connectors");
        // The colours a waterfall has when none is chosen are the library's.
        assert_eq!(default_color("bars.decrease", "light", None).as_deref(), Some("#EE6666"));
        assert_eq!(default_color("bars.increase", "light", None), default_color("bars.increase", "light", None));
        assert_ne!(default_color("bars.increase", "light", None), default_color("bars.total", "light", None));
    }

    #[test]
    fn a_gauge_has_a_scale_a_dial_and_segments_and_none_of_an_axis_chart() {
        use ChartTypeV1::{Gauge, Line};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        let gauge = ids(options_for(C::Gauge, Gauge).collect());
        assert_eq!(gauge.len(), 13, "{gauge:?}");
        assert!(options_for(C::Gauge, Line).next().is_none());
        // Of the labels, a dial has the text, which its value and the ends of its scale are written in.
        let labels = ids(options_for(C::DataLabels, Gauge).collect());
        assert_eq!(labels, ["data_labels.size", "data_labels.color", "data_labels.bold"]);
        assert!(series_options_for(Gauge).is_empty() && series_wide_options_for(Gauge).is_empty());
        // What is chosen reaches the library under its own names.
        let ask = |pairs: &[(&str, Value)]| apply(Gauge, &style(pairs));
        let library = ask(&[("gauge.min", json!(10.0)), ("gauge.max", json!(500.0)), ("gauge.sweep", json!(180.0)), ("gauge.value_text", json!("{c} km/h")), ("gauge.rings", json!(true))]).specific;
        assert_eq!(library.get("min"), Some(&json!(10.0)));
        assert_eq!(library.get("sweep_angle"), Some(&json!(180)));
        assert_eq!(library.get("value_formatter"), Some(&json!("{c} km/h")));
        assert_eq!(library.get("multi_ring"), Some(&json!(true)));
        assert!(ask(&[]).specific.is_empty(), "the library's own dial is the default");
        // The segments are a list: the first has a colour only, and the others a start and a colour. However many
        // there are, they reach the library in order, with a colour for each.
        let saved = json!([{}, {"at": 0.5, "color": "#112233"}, {"at": 0.2}, {"at": 0.9}, {"at": "x"}, {"at": 0.2}]);
        let segments = ask(&[(ID_SEGMENTS, saved)]).specific;
        assert_eq!(segments.get("thresholds"), Some(&json!([0.2, 0.5, 0.9])), "in order, and four are possible");
        let colors = segments["colors"].as_array().unwrap();
        assert_eq!(colors.len(), 4, "a colour for each segment");
        assert_eq!(colors[2], json!("#112233"));
        let theme = charts_rs::get_theme("light");
        let themed = |index: usize| json!(hex_of(theme.series.colors[index % theme.series.colors.len()]));
        // Of the two that start at 0.2 the one added last is drawn, and has the colour of its place in the ordered list.
        assert_eq!((&colors[0], &colors[1], &colors[3]), (&themed(0), &themed(2), &themed(4)));
        // The library is given only the segments that show: with the scale from 0.2 to 0.4, the one that started
        // at 0.1 is the first drawn, and what starts at the top or beyond it is not drawn.
        let narrow = ask(&[(ID_SEGMENTS, json!([{"color": "#000001"}, {"at": 0.3, "color": "#000003"}, {"at": 0.1, "color": "#000002"}, {"at": 0.4}, {"at": 0.9}])), ("gauge.min", json!(0.2)), ("gauge.max", json!(0.4))]).specific;
        assert_eq!(narrow.get("thresholds"), Some(&json!([0.3])));
        assert_eq!(narrow.get("colors"), Some(&json!(["#000002", "#000003"])));
        // Where nothing but one segment shows there is nothing to divide the scale with.
        let one = ask(&[(ID_SEGMENTS, json!([{}, {"at": 0.1}, {"at": 0.9}])), ("gauge.min", json!(0.2)), ("gauge.max", json!(0.4))]).specific;
        assert!(one.get("thresholds").is_none());
        // With only the first segment, there is nothing to divide the scale with.
        assert!(ask(&[(ID_SEGMENTS, json!([{"color": "#112233"}]))]).specific.is_empty());
        assert!(ask(&[(ID_SEGMENTS, json!("nothing"))]).specific.is_empty());
        assert!(apply(Line, &style(&[(ID_SEGMENTS, json!([{}, {"at": 40}]))])).specific.is_empty(), "other charts have none");
        let read = read_segments(&write_segments(&[Segment { start: None, color: None }, Segment { start: Some(3.0), color: Some("#abcdef".to_string()) }]));
        assert_eq!(read, [Segment { start: None, color: None }, Segment { start: Some(3.0), color: Some("#abcdef".to_string()) }]);
    }

    #[test]
    fn an_axis_takes_the_value_of_the_axes_together_unless_it_has_its_own() {
        let children = ["X Axis", "Y Axis"];
        let mut style = BTreeMap::new();
        // Nothing is set: every part has the theme's value.
        let nothing = resolve_axis(&style, AxisLevel::Axes, "x_axis.line_color", &children);
        assert_eq!((nothing.origin.clone(), nothing.status().as_deref()), (Origin::ThemeDefault, Some("Theme default")));
        // The axes together are set: they say who can change it, and the axes show where theirs comes from.
        set_explicit(&mut style, &axis_key(AxisLevel::Axes, "x_axis.line_color"), Some(json!("#ff0000")));
        let base = resolve_axis(&style, AxisLevel::Axes, "x_axis.line_color", &children);
        assert!(base.is_own());
        assert_eq!(base.status().as_deref(), Some("Can be overridden by X Axis and Y Axis"));
        for (level, id) in [(AxisLevel::X, "x_axis.line_color"), (AxisLevel::Y, "y_axis.line_color"), (AxisLevel::YRight, "y_axis.line_color"), (AxisLevel::XValue, "y_axis.line_color")] {
            let inherited = resolve_axis(&style, level, id, &[]);
            assert_eq!((inherited.value.clone(), inherited.status().as_deref()), (Some(json!("#ff0000")), Some("Set by Axes")), "{level:?}");
        }
        // An axis with a value of its own keeps it, and nothing under it can change that.
        set_explicit(&mut style, "y_axis.line_color", Some(json!("#0000ff")));
        let own = resolve_axis(&style, AxisLevel::Y, "y_axis.line_color", &[]);
        assert_eq!((own.value.clone(), own.status()), (Some(json!("#0000ff")), None));
        assert_eq!(resolve_axis(&style, AxisLevel::X, "x_axis.line_color", &[]).value, Some(json!("#ff0000")), "the other axis is as it was");
        // The chart is given what the user is shown: red for the axis without a value, blue for the other.
        let library = apply(ChartTypeV1::Line, &style);
        assert_eq!(library.chart.get("x_axis_stroke_color"), Some(&json!("#ff0000")));
        assert_eq!(library.y_axis.get("axis_stroke_color"), Some(&json!("#0000ff")));
        // A setting that is not one of both axes (a name written for one of them) is never taken from the axes.
        set_explicit(&mut style, "axes.title", Some(json!("Nope")));
        assert_eq!(resolve_axis(&style, AxisLevel::X, "x_axis.title", &[]).origin, Origin::ThemeDefault);
    }

    #[test]
    fn a_part_takes_the_nearest_value_above_it_and_says_which_part_that_is() {
        let layers = |all: Option<&str>, series: Option<&str>, entry: Option<&str>| {
            vec![
                ("Series".to_string(), all.map(|c| json!(c))),
                ("Selection".to_string(), series.map(|c| json!(c))),
                ("Q1".to_string(), entry.map(|c| json!(c))),
            ]
        };
        let below = ["its entries".to_string()];
        // Nothing set anywhere: every part has the theme's.
        assert_eq!(resolve_values(&layers(None, None, None), 2, &[]).status().as_deref(), Some("Theme default"));
        // Set at the top: it reaches down, and each part below says who set it.
        let top = layers(Some("#111111"), None, None);
        assert_eq!(resolve_values(&top, 0, &below).status().as_deref(), Some("Can be overridden by its entries"));
        let series = resolve_values(&top, 1, &[]);
        assert_eq!((series.value.clone(), series.status().as_deref()), (Some(json!("#111111")), Some("Set by Series")));
        assert_eq!(resolve_values(&top, 2, &[]).status().as_deref(), Some("Set by Series"));
        // The series sets its own: the entry takes that one, from the nearest part above it.
        let mid = layers(Some("#111111"), Some("#222222"), None);
        let entry = resolve_values(&mid, 2, &[]);
        assert_eq!((entry.value.clone(), entry.status().as_deref()), (Some(json!("#222222")), Some("Set by Selection")));
        assert_eq!(resolve_values(&mid, 1, &[]).status(), None, "its own, and nothing under it can change it");
        // What a part goes back to when its own value is taken away.
        assert_eq!(fallback_origin(&mid, 1), Origin::From("Series".to_string()));
        assert_eq!(fallback_origin(&layers(None, Some("#222222"), None), 1), Origin::ThemeDefault);
        // The entry's own value over all of them, equal to what is above it: still its own.
        let same = layers(Some("#111111"), None, Some("#111111"));
        assert!(resolve_values(&same, 2, &[]).is_own());
    }

    #[test]
    fn a_value_chosen_that_equals_the_default_is_kept_as_chosen() {
        let mut style = BTreeMap::new();
        let default = default_color("x_axis.line_color", "light", None).unwrap();
        set_explicit(&mut style, "x_axis.line_color", Some(json!(default)));
        assert_eq!(style.get("x_axis.line_color"), Some(&json!(default)));
        set_explicit(&mut style, "x_axis.line_color", None);
        assert!(style.is_empty());
    }

    #[test]
    fn an_area_chart_has_filled_lines_that_are_as_solid_as_asked_and_a_setting_for_filling_of_its_own() {
        use ChartTypeV1::{Area, Line};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        assert_eq!(ids(options_for(C::Areas, Area).collect()), ["areas.opacity", ID_AREA_STACKING]);
        assert!(options_for(C::Areas, Line).next().is_none(), "a line chart has no areas");
        // The areas are always given, so what is drawn is what the panel says.
        let plain = apply(Area, &BTreeMap::new());
        assert_eq!(plain.chart.get("series_fill"), Some(&json!(true)));
        assert_eq!(plain.chart.get("series_fill_opacity"), Some(&json!(0.5)));
        let solid = apply(Area, &style(&[("areas.opacity", json!(80))]));
        assert_eq!(solid.chart.get("series_fill_opacity"), Some(&json!(0.8)));
        assert!(apply(Line, &BTreeMap::new()).chart.get("series_fill").is_none());
        // A series says otherwise for itself, under the setting its type has.
        let series_ids = |chart_type| series_options_for(chart_type).into_iter().map(|option| option.id).collect::<Vec<_>>();
        assert!(series_ids(Area).contains(&"series.area_fill") && !series_ids(Area).contains(&"series.fill"));
        assert!(series_ids(Line).contains(&"series.fill") && !series_ids(Line).contains(&"series.area_fill"));
        assert_eq!(apply_series(Area, &style(&[("series.area_fill", json!(false))])).get("fill"), Some(&json!(false)));
        // The same drawing, filled and solid, differs from the line, and what is solid changes it.
        let draw = |chart_type, pairs: &[(&str, Value)]| {
            let mut input = crate::chart_render::sample_axis_chart();
            input.style = apply(chart_type, &style(pairs));
            crate::chart_render::render_axis_chart_png(&input, 360.0, 240.0, 1.0).unwrap()
        };
        assert_ne!(draw(Line, &[]), draw(Area, &[]));
        assert_ne!(draw(Area, &[]), draw(Area, &[("areas.opacity", json!(100))]));
    }

    /// Writes pictures of an area chart for inspection when `AKHSIA_AREA_PNG` names a folder.
    #[test]
    fn writes_sample_area_charts_for_inspection() {
        let Ok(folder) = std::env::var("AKHSIA_AREA_PNG") else { return };
        for (name, pairs) in [("overlapping", vec![]), ("stacked", vec![(ID_AREA_STACKING, json!("stack"))]), ("shares", vec![(ID_AREA_STACKING, json!("percent"))])] {
            let mut input = crate::chart_render::sample_axis_chart();
            input.stacking = match name {
                "stacked" => crate::chart_render::Stacking::Stacked,
                "shares" => crate::chart_render::Stacking::Shares,
                _ => crate::chart_render::Stacking::SideBySide,
            };
            input.title = format!("Area chart, {name}");
            input.style = apply(ChartTypeV1::Area, &style(&pairs));
            let png = crate::chart_render::render_axis_chart_png(&input, 360.0, 240.0, 1.0).unwrap();
            std::fs::write(format!("{folder}/area_{name}.png"), png).unwrap();
        }
        for (name, chart_type) in [("histogram", ChartTypeV1::Histogram), ("funnel", ChartTypeV1::Funnel), ("heatmap", ChartTypeV1::Heatmap), ("treemap", ChartTypeV1::Treemap), ("radar", ChartTypeV1::Radar)] {
            std::fs::write(format!("{folder}/{name}.png"), draw_sample(chart_type, &BTreeMap::new())).unwrap();
        }
    }

    #[test]
    fn a_histogram_counts_into_bins_it_has_settings_for_and_has_no_categories() {
        use ChartTypeV1::{Histogram, Line};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        assert_eq!(ids(options_for(C::Bins, Histogram).collect()), ["bins.count", "bins.width", "bins.from", "bins.to", "bins.percent", "bins.gap", ID_HISTOGRAM_STACKING]);
        assert!(options_for(C::Bins, Line).next().is_none());
        // What labels the categories of other charts means nothing to a row of numbers.
        let x: Vec<&str> = ids(options_for(C::XAxis, Histogram).collect());
        assert!(!x.contains(&"x_axis.gap") && !x.contains(&"x_axis.overflow") && !x.contains(&ID_X_SORT), "{x:?}");
        assert!(ids(options_for(C::XAxis, Line).collect()).contains(&"x_axis.gap"));
        let out = apply(Histogram, &style(&[("bins.count", json!(8)), ("bins.width", json!(2.5)), ("bins.percent", json!(true)), ("bins.from", json!(10))]));
        assert_eq!(out.specific.get("bin_count"), Some(&json!(8)));
        assert_eq!(out.specific.get("bin_width"), Some(&json!(2.5)));
        assert_eq!(out.specific.get("percent"), Some(&json!(true)));
        assert_eq!(out.chart.get("x_axis_min"), Some(&json!(10.0)), "the start is the first bin's left edge");
        // Each setting changes the picture.
        let draw = |pairs: &[(&str, Value)]| draw_sample(Histogram, &style(pairs));
        let plain = draw(&[]);
        for pair in [("bins.count", json!(5)), ("bins.width", json!(20)), ("bins.percent", json!(true)), ("bins.gap", json!(8)), ("bins.from", json!(0)), ("bins.to", json!(150))] {
            assert_ne!(plain, draw(&[(pair.0, pair.1.clone())]), "{} = {} does not change the picture", pair.0, pair.1);
        }
    }

    #[test]
    fn a_radar_chart_has_a_web_and_filled_shapes_that_are_as_solid_as_asked() {
        use ChartTypeV1::{Line, Radar};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        assert_eq!(ids(options_for(C::Radar, Radar).collect()), ["radar.shape", "radar.rings", "radar.opacity"]);
        assert!(options_for(C::Radar, Line).next().is_none());
        let plain = apply(Radar, &BTreeMap::new());
        assert_eq!((plain.chart.get("series_fill"), plain.chart.get("series_fill_opacity")), (Some(&json!(true)), Some(&json!(0.2))));
        assert_eq!(apply(Radar, &style(&[("radar.opacity", json!(60)), ("radar.shape", json!("circle")), ("radar.rings", json!(8))])).chart.get("series_fill_opacity"), Some(&json!(0.6)));
        let series_ids = series_options_for(Radar).into_iter().map(|option| option.id).collect::<Vec<_>>();
        assert_eq!(series_ids, ["series.area_fill"], "a shape can only be filled or not");
        let draw = |pairs: &[(&str, Value)]| draw_sample(Radar, &style(pairs));
        let plain = draw(&[]);
        for pair in [("radar.shape", json!("circle")), ("radar.rings", json!(8)), ("radar.opacity", json!(90))] {
            assert_ne!(plain, draw(&[(pair.0, pair.1.clone())]), "{} = {} does not change the picture", pair.0, pair.1);
        }
    }

    #[test]
    fn a_treemap_has_tiles_with_a_gap_and_no_axes() {
        use ChartTypeV1::{Line, Treemap};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        assert_eq!(ids(options_for(C::Treemap, Treemap).collect()), ["treemap.gap"]);
        assert!(options_for(C::Treemap, Line).next().is_none());
        assert_eq!(apply(Treemap, &style(&[("treemap.gap", json!(6))])).specific.get("item_gap"), Some(&json!(6)));
        assert_ne!(draw_sample(Treemap, &BTreeMap::new()), draw_sample(Treemap, &style(&[("treemap.gap", json!(12))])));
    }

    #[test]
    fn a_heatmap_has_a_scale_of_colours_and_labels_for_its_rows_and_columns() {
        use ChartTypeV1::{Heatmap, Line};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        assert_eq!(ids(options_for(C::Heatmap, Heatmap).collect()), ["heatmap.low", "heatmap.high", "heatmap.steps", "heatmap.min", "heatmap.max", "heatmap.label_size", "heatmap.symbol"]);
        assert!(options_for(C::Heatmap, Line).next().is_none());
        // The rows are labels, so the settings of a scale of numbers up the side mean nothing.
        let y = ids(options_for(C::YAxis, Heatmap).collect());
        assert!(!y.contains(&"y_axis.min") && !y.contains(&"y_axis.scale") && !y.contains(&"y_axis.inverse"), "{y:?}");
        assert!(ids(options_for(C::YAxis, Line).collect()).contains(&"y_axis.scale"));
        // What is chosen goes in the one object the library keeps the scale in; nothing chosen gives it nothing.
        assert!(apply(Heatmap, &BTreeMap::new()).specific.is_empty());
        let out = apply(Heatmap, &style(&[("heatmap.low", json!("#112233")), ("heatmap.steps", json!(4)), ("heatmap.symbol", json!("circle")), ("heatmap.max", json!(80))]));
        assert_eq!(out.specific.get("series"), Some(&json!({ "min_color": "#112233", "steps": 4, "symbol": "circle", "max": 80.0 })));
        let draw = |pairs: &[(&str, Value)]| draw_sample(Heatmap, &style(pairs));
        let plain = draw(&[]);
        for pair in [("heatmap.low", json!("#0000ff")), ("heatmap.high", json!("#00ff00")), ("heatmap.steps", json!(3)), ("heatmap.min", json!(20)), ("heatmap.max", json!(200)), ("heatmap.symbol", json!("circle"))] {
            assert_ne!(plain, draw(&[(pair.0, pair.1.clone())]), "{} = {} does not change the picture", pair.0, pair.1);
        }
    }

    #[test]
    fn a_funnel_has_stages_it_has_settings_for_and_no_axes() {
        use ChartTypeV1::{Funnel, Line};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        assert_eq!(ids(options_for(C::Funnel, Funnel).collect()), ["funnel.labels", "funnel.align", "funnel.gap", "funnel.min_width", "funnel.ascending"]);
        assert!(options_for(C::Funnel, Line).next().is_none());
        let out = apply(Funnel, &style(&[("funnel.labels", json!("inside")), ("funnel.gap", json!(8)), ("funnel.ascending", json!(true))]));
        assert_eq!(out.specific.get("series_label_position"), Some(&json!("inside")));
        assert_eq!(out.specific.get("funnel_gap"), Some(&json!(8)));
        assert_eq!(out.specific.get("sort_ascending"), Some(&json!(true)));
        let draw = |pairs: &[(&str, Value)]| draw_sample(Funnel, &style(pairs));
        let plain = draw(&[]);
        for pair in [("funnel.labels", json!("left")), ("funnel.align", json!("left")), ("funnel.gap", json!(12)), ("funnel.min_width", json!(120)), ("funnel.ascending", json!(true))] {
            assert_ne!(plain, draw(&[(pair.0, pair.1.clone())]), "{} = {} does not change the picture", pair.0, pair.1);
        }
    }

    #[test]
    fn a_scatter_chart_has_a_scale_of_numbers_on_each_axis_and_its_points_with_their_trend() {
        use ChartTypeV1::{Line, Scatter};
        let ids = |options: Vec<&StyleOption>| options.into_iter().map(|option| option.id).collect::<Vec<_>>();
        assert_eq!(
            ids(options_for(C::Scatter, Scatter).collect()),
            ["scatter.bubble_min", "scatter.bubble_max", "scatter.trend", "scatter.trend_order", "scatter.trend_formula", ID_FROM_ZERO, ID_HISTOGRAMS, ID_CONTOURS]
        );
        assert!(options_for(C::Scatter, Line).next().is_none());
        // The points have the markers of a line, but not its line, and are not ranked or sorted.
        let groups = series_options_for(Scatter).into_iter().map(|option| option.group).collect::<Vec<_>>();
        assert!(!groups.is_empty() && groups.iter().all(|group| *group == "Markers"));
        assert!(options_for(C::XAxis, Scatter).all(|option| option.id != ID_X_SORT));
        // The scale along the bottom keeps the settings of a value axis under its own ids, apart from the axis up the side.
        let mut saved = BTreeMap::new();
        set(&mut saved, "y_axis.size", Some(json!(20.0)));
        set_x_value(&mut saved, "y_axis.size", Some(json!(9.0)));
        set_x_value(&mut saved, "y_axis.title", Some(json!("Height")));
        assert_eq!(x_value_id("y_axis.size"), "x_value.size");
        let library = apply(Scatter, &saved);
        assert_eq!(library.y_axis.get("axis_font_size"), Some(&json!(20)));
        assert_eq!(library.x_value_axis.get("axis_font_size"), Some(&json!(9)));
        assert_eq!(library.chart.get("x_axis_title"), Some(&json!("Height")), "the library writes the title from the chart's option");
        assert!(apply(Line, &saved).x_value_axis.is_empty(), "only a scatter chart has it");
        assert_eq!(x_value_values(&saved).get("y_axis.title"), Some(&json!("Height")));
        assert!(reset_components(&mut saved, &[C::XValueAxis]) && saved.keys().all(|id| !id.starts_with("x_value.")) && saved.contains_key("y_axis.size"));
        // The histograms and contours are the library's objects, on or off; the trend line is a choice.
        let ask = |pairs: &[(&str, Value)]| apply(Scatter, &style(pairs)).specific;
        assert_eq!(ask(&[(ID_HISTOGRAMS, json!(true))]).get("marginal"), Some(&json!({})));
        assert_eq!(ask(&[(ID_CONTOURS, json!(true))]).get("contour"), Some(&json!({})));
        assert_eq!(ask(&[("scatter.trend", json!("linear"))]).get("regression"), Some(&json!("linear")));
        assert!(ask(&[]).is_empty() && apply(Line, &style(&[(ID_HISTOGRAMS, json!(true))])).specific.is_empty());
    }

    #[test]
    fn a_pie_is_asked_for_its_labels_and_shape_and_its_labels_can_be_hidden() {
        let mut saved = BTreeMap::new();
        set(&mut saved, "pie.hole", Some(json!(60.0)));
        set(&mut saved, "pie.rose", Some(json!(true)));
        set(&mut saved, "pie.labels.position", Some(json!("inside")));
        set(&mut saved, "pie.labels.text", Some(json!("{a}")));
        set(&mut saved, "pie.end", Some(json!(90.0)));
        let library = apply(ChartTypeV1::Pie, &saved);
        assert_eq!(library.specific.get("inner_radius"), Some(&json!(60)));
        assert_eq!(library.specific.get("rose_type"), Some(&json!(true)));
        assert_eq!(library.specific.get("series_label_position"), Some(&json!("inside")));
        assert_eq!(library.specific.get("end_angle"), Some(&json!(90)));
        assert_eq!(library.chart.get("series_label_formatter"), Some(&json!("{a}")));
        // Turning the labels off asks for none on any slice, whatever the thin-slice setting says.
        set(&mut saved, "pie.labels.min_angle", Some(json!(10.0)));
        set(&mut saved, "pie.labels.show", Some(json!(false)));
        assert_eq!(apply(ChartTypeV1::Pie, &saved).specific.get("min_show_label_angle"), Some(&json!(361)));
        // Defaults are not saved.
        set(&mut saved, "pie.hole", Some(json!(0.0)));
        assert!(!saved.contains_key("pie.hole"));
    }

    #[test]
    fn the_line_width_is_the_charts_and_reaches_the_library_unless_it_is_the_default() {
        let mut style = BTreeMap::new();
        set(&mut style, ID_SERIES_WIDTH, Some(Value::from(5.0)));
        assert_eq!(apply(ChartTypeV1::Line, &style).chart.get("series_stroke_width"), Some(&Value::from(5.0)));
        set(&mut style, ID_SERIES_WIDTH, Some(Value::from(2.0)));
        assert!(style.is_empty(), "the default is not worth saving");
        assert_eq!(series_wide_options().count(), 1);
        assert!(chart_options().all(|option| option.id != ID_SERIES_WIDTH), "it is not one of the chart's own settings");
    }

    #[test]
    fn nothing_saved_gives_the_library_nothing() {
        assert_eq!(apply(ChartTypeV1::Line, &BTreeMap::new()), LibraryStyle::default());
    }

    #[test]
    fn values_become_the_librarys_options() {
        let out = apply(ChartTypeV1::Line, &style(&[
            ("title.text", json!("Visits")),
            ("title.size", json!(22)),
            ("title.bold", json!(false)),
            ("title.align", json!("left")),
            ("legend.show", json!(false)),
            ("legend.position", json!("bottom")),
            ("x_axis.rotate", json!(45)),
            ("x_axis.show", json!(false)),
            ("grid.show", json!(false)),
            ("grid.dash", json!("4,2")),
            ("y_axis.min", json!(0)),
            ("y_axis.title", json!("Units")),
            ("y_axis.inverse", json!(true)),
            (ID_DATA_LABELS, json!(true)),
        ]));
        assert_eq!(out.chart["title_text"], "Visits");
        assert_eq!(out.chart["title_font_size"], 22);
        assert_eq!(out.chart["title_font_weight"], "normal", "bold off is the normal weight");
        assert_eq!(out.chart["title_align"], "left");
        assert_eq!(out.chart["legend_show"], false);
        assert_eq!(out.chart["legend_position"], "bottom");
        assert!((out.chart["x_axis_name_rotate"].as_f64().unwrap() - std::f64::consts::FRAC_PI_4).abs() < 1e-3, "degrees are radians");
        assert_eq!(out.chart["x_axis_hidden"], true, "not shown is hidden");
        assert_eq!(out.chart["grid_stroke_color"], "transparent");
        assert_eq!(out.chart["grid_stroke_dash_array"], "4,2");
        assert_eq!(out.y_axis["axis_min"].as_f64(), Some(0.0));
        assert_eq!(out.y_axis["axis_title"], "Units");
        assert_eq!(out.y_axis["axis_inverse"], true);
        assert!(out.data_labels);
    }

    #[test]
    fn values_of_the_wrong_kind_or_for_unknown_options_are_ignored() {
        let out = apply(ChartTypeV1::Line, &style(&[
            ("title.size", json!("big")),
            ("legend.position", json!("sideways")),
            ("nonsense", json!(1)),
            ("grid.show", json!(true)),
            ("grid.dash", json!("")),
            ("title.text", json!("")),
        ]));
        assert_eq!(out, LibraryStyle::default());
    }

    #[test]
    fn setting_a_value_saves_it_and_the_default_or_none_takes_it_out() {
        let mut saved = BTreeMap::new();
        set(&mut saved, "title.size", Some(json!(24)));
        assert_eq!(saved["title.size"], 24);
        set(&mut saved, "title.size", Some(json!(18)));
        assert!(saved.is_empty(), "the default is not saved");
        set(&mut saved, "y_axis.min", Some(json!(5.0)));
        assert_eq!(saved.len(), 1);
        set(&mut saved, "y_axis.min", None);
        assert!(saved.is_empty());
        set(&mut saved, "nonsense", Some(json!(1)));
        assert!(saved.is_empty(), "an option that is not known is not saved");
    }

    #[test]
    fn the_library_draws_a_chart_with_every_option_set_to_a_value_that_is_not_the_default() {
        let mut saved = BTreeMap::new();
        for option in OPTIONS {
            let value = match option.kind {
                K::Toggle { default } => json!(!default),
                K::Text => json!("Text"),
                K::Choice { choices, default } => json!(choices.iter().find(|(value, _)| *value != default).map(|(value, _)| *value).unwrap()),
                K::Number { min, max, default, .. } => json!(if (default - max).abs() > 1e-9 { max } else { min }),
                K::OptionalNumber { .. } => json!(if option.id.ends_with(".min") { 0 } else { 500 }),
                K::Color => json!("#336699"),
                K::Segments => json!([{"color": "#336699"}, {"at": 40, "color": "#996633"}]),
            };
            set(&mut saved, option.id, Some(value));
        }
        assert!(saved.len() >= OPTIONS.len() - 4, "{} of {} saved", saved.len(), OPTIONS.len());
        let mut input = crate::chart_render::sample_axis_chart();
        input.style = apply(ChartTypeV1::Line, &saved);
        // The axis texts are not in the table's mapping; they have their own fields.
        input.x_prefix = "<".to_string();
        crate::chart_render::render_axis_chart_png(&input, 480.0, 300.0, 1.0).expect("the library accepts every option");
    }

    #[test]
    fn turning_the_grid_off_and_the_title_on_changes_what_is_drawn() {
        let draw = |pairs: &[(&str, Value)]| {
            let mut input = crate::chart_render::sample_axis_chart();
            input.style = apply(ChartTypeV1::Line, &style(pairs));
            crate::chart_render::render_axis_chart_png(&input, 360.0, 240.0, 1.0).unwrap()
        };
        let plain = draw(&[]);
        assert_ne!(plain, draw(&[("grid.show", json!(false))]), "the grid lines are gone");
        assert_ne!(plain, draw(&[("title.text", json!("Visits"))]), "there is a title");
        assert_ne!(plain, draw(&[("legend.show", json!(false))]), "there is no legend");
        assert_eq!(plain, draw(&[("legend.show", json!(true))]), "the default changes nothing");
    }

    #[test]
    fn every_colour_option_changes_the_picture_when_it_is_made_see_through() {
        // What makes the part visible in the sample chart, so a change of its colour can be seen.
        let companions = [
            ("title.color", ("title.text", json!("Visits"))),
            ("subtitle.color", ("subtitle.text", json!("Last week"))),
            ("x_axis.line_color", ("x_axis.line_width", json!(4.0))),
            ("y_axis.line_color", ("y_axis.line_width", json!(4.0))),
            ("data_labels.color", (ID_DATA_LABELS, json!(true))),
        ];
        let draw = |id: &str, color: &str| {
            let mut saved = BTreeMap::new();
            set(&mut saved, id, Some(json!(color)));
            if let Some((_, (companion, value))) = companions.iter().find(|(owner, _)| *owner == id) {
                set(&mut saved, companion, Some(value.clone()));
            }
            // A waterfall has colours of its own, which only a waterfall shows.
            let waterfall = option(id).is_some_and(|option| option.types == [ChartTypeV1::Waterfall]);
            if option(id).is_some_and(|option| option.types == [ChartTypeV1::Heatmap]) {
                let mut input = crate::chart_render::sample_heatmap_chart();
                input.style = apply(ChartTypeV1::Heatmap, &saved);
                return crate::chart_render::render_chart_png(&crate::chart_render::ChartInput::Heatmap(input), 360.0, 240.0, 1.0).unwrap();
            }
            if option(id).is_some_and(|option| option.types == [ChartTypeV1::Gauge]) {
                let mut input = crate::chart_render::sample_gauge_chart();
                input.style = apply(ChartTypeV1::Gauge, &saved);
                return crate::chart_render::render_chart_png(&crate::chart_render::ChartInput::Gauge(input), 360.0, 240.0, 1.0).unwrap();
            }
            let (chart_type, mut input) = if waterfall {
                (ChartTypeV1::Waterfall, crate::chart_render::sample_waterfall_chart())
            } else {
                (ChartTypeV1::Line, crate::chart_render::sample_axis_chart())
            };
            input.style = apply(chart_type, &saved);
            crate::chart_render::render_axis_chart_png(&input, 360.0, 240.0, 1.0).unwrap()
        };
        let mut unchanged = Vec::new();
        for option in OPTIONS.iter().filter(|option| matches!(option.kind, K::Color)) {
            if draw(option.id, "#cc3333ff") == draw(option.id, "#cc333340") {
                unchanged.push(option.id);
            }
        }
        assert!(unchanged.is_empty(), "alpha makes no difference for {unchanged:?}");
    }

    /// Draws the sample chart of a type with a style saved as it is, with the parts made visible that a setting
    /// could not otherwise be seen on.
    fn draw_sample(chart_type: ChartTypeV1, saved: &BTreeMap<String, Value>) -> Vec<u8> {
        use crate::chart_render::{ChartInput, render_chart_png};
        let mut saved = saved.clone();
        for (id, value) in [("title.text", json!("Visits")), ("subtitle.text", json!("Last week")), (ID_DATA_LABELS, json!(true))] {
            saved.entry(id.to_string()).or_insert(value);
        }
        let input = match chart_type {
            ChartTypeV1::Gauge => {
                let mut input = crate::chart_render::sample_gauge_chart();
                input.style = apply(chart_type, &saved);
                ChartInput::Gauge(input)
            }
            ChartTypeV1::Scatter => {
                let mut input = crate::chart_render::sample_scatter_chart();
                input.style = apply(chart_type, &saved);
                ChartInput::Scatter(input)
            }
            ChartTypeV1::Waterfall => {
                let mut input = crate::chart_render::sample_waterfall_chart();
                input.style = apply(chart_type, &saved);
                ChartInput::Axis(input)
            }
            ChartTypeV1::Radar => {
                let mut input = crate::chart_render::sample_axis_chart();
                input.kind = crate::chart_render::AxisKind::Radar;
                input.style = apply(chart_type, &saved);
                ChartInput::Axis(input)
            }
            ChartTypeV1::Treemap => {
                let mut input = crate::chart_render::sample_treemap_chart();
                input.style = apply(chart_type, &saved);
                ChartInput::Pie(input)
            }
            ChartTypeV1::Heatmap => {
                let mut input = crate::chart_render::sample_heatmap_chart();
                input.style = apply(chart_type, &saved);
                ChartInput::Heatmap(input)
            }
            ChartTypeV1::Funnel => {
                let mut input = crate::chart_render::sample_funnel_chart();
                input.style = apply(chart_type, &saved);
                ChartInput::Pie(input)
            }
            ChartTypeV1::Histogram => {
                let mut input = crate::chart_render::sample_histogram_chart();
                input.style = apply(chart_type, &saved);
                ChartInput::Axis(input)
            }
            _ => {
                let mut input = crate::chart_render::sample_axis_chart();
                input.style = apply(chart_type, &saved);
                ChartInput::Axis(input)
            }
        };
        // A radar chart needs room for its web inside what the title and the legend leave.
        let (width, height) = if chart_type == ChartTypeV1::Radar { (420.0, 340.0) } else { (240.0, 160.0) };
        render_chart_png(&input, width, height, 1.0).expect("the library accepts it")
    }

    #[test]
    fn a_setting_left_alone_draws_what_it_does_when_set_to_the_default_we_show() {
        // The default shown in a panel is only true if the chart draws the same with the setting left out as
        // with the setting saved at that default.
        let mut mismatched = Vec::new();
        let mut compared = 0;
        for chart_type in [ChartTypeV1::Line, ChartTypeV1::Area, ChartTypeV1::Histogram, ChartTypeV1::Funnel, ChartTypeV1::Heatmap, ChartTypeV1::Treemap, ChartTypeV1::Radar, ChartTypeV1::Waterfall, ChartTypeV1::Gauge, ChartTypeV1::Scatter] {
            let plain = draw_sample(chart_type, &BTreeMap::new());
            for option in OPTIONS.iter().filter(|option| option.applies_to(chart_type) && !matches!(option.maps, M::Handled)) {
                let default = match option.kind {
                    K::Toggle { default } => json!(default),
                    K::Choice { default, .. } => json!(default),
                    K::Number { default, .. } => json!(default),
                    K::Color => match default_color(option.id, "light", None) {
                        Some(color) => json!(color),
                        None => continue,
                    },
                    _ => continue,
                };
                if [ID_DATA_LABELS, "title.text", "subtitle.text"].contains(&option.id) {
                    continue;
                }
                let mut saved = BTreeMap::new();
                saved.insert(option.id.to_string(), default.clone());
                compared += 1;
                if draw_sample(chart_type, &saved) != plain {
                    mismatched.push(format!("{chart_type:?} {} = {default}", option.id));
                }
            }
        }
        assert!(compared > 60, "only {compared} settings were compared");
        assert!(mismatched.is_empty(), "drawn differently once set to the default shown:\n{}", mismatched.join("\n"));
    }

    #[test]
    fn the_theme_and_padding_reach_the_library_and_change_the_picture() {
        let out = apply(ChartTypeV1::Line, &style(&[("chart.theme", json!("dark")), ("chart.padding", json!(20))]));
        assert_eq!(out.chart["theme"], "dark");
        assert_eq!(out.chart["margin"], 20, "one number is all four sides");
        let draw = |pairs: &[(&str, Value)]| {
            let mut input = crate::chart_render::sample_axis_chart();
            input.style = apply(ChartTypeV1::Line, &style(pairs));
            crate::chart_render::render_axis_chart_png(&input, 360.0, 240.0, 1.0).unwrap()
        };
        assert_ne!(draw(&[]), draw(&[("chart.theme", json!("dark"))]));
        assert_ne!(draw(&[]), draw(&[("chart.padding", json!(40))]));
    }

    #[test]
    fn a_background_colour_is_drawn_behind_the_chart() {
        let png = |background: Option<&str>| {
            let mut input = crate::chart_render::sample_axis_chart();
            input.background = background.map(String::from);
            crate::chart_render::render_axis_chart_png(&input, 200.0, 120.0, 1.0).unwrap()
        };
        let pixel = |png: &[u8]| *image::load_from_memory(png).unwrap().to_rgba8().get_pixel(2, 2);
        assert_eq!(pixel(&png(Some("#336699"))).0, [0x33, 0x66, 0x99, 0xff]);
        assert_eq!(pixel(&png(None)).0[..3], [255, 255, 255], "the light theme is white");
        assert!(pixel(&png(Some("#33669940"))).0[3] < 255, "the colour may be see-through");
    }

    #[test]
    fn a_number_is_kept_within_its_range() {
        assert_eq!(apply(ChartTypeV1::Line, &style(&[("title.size", json!(500))])).chart["title_font_size"], 72);
        assert_eq!(apply(ChartTypeV1::Line, &style(&[("title.size", json!(1))])).chart["title_font_size"], 6);
    }

    #[test]
    fn the_default_of_an_option_is_not_worth_saving() {
        let size = option("title.size").unwrap();
        assert!(is_default(size, &json!(18)) && !is_default(size, &json!(20)));
        assert!(is_default(option("legend.show").unwrap(), &json!(true)));
        assert!(is_default(option("title.text").unwrap(), &json!("")));
    }

    /// The tables of the library, read from its own source: see `tools/chart-schema`.
    fn schema() -> Value {
        serde_json::from_str(include_str!("chart_schema.json")).expect("the schema is JSON")
    }

    fn library_entry<'a>(schema: &'a Value, table: &str, key: &str) -> Option<&'a Value> {
        schema[table].as_array()?.iter().find(|entry| entry["name"] == key)
    }

    #[test]
    fn every_colour_option_has_a_default_that_is_the_colour_the_library_draws_with() {
        for option in OPTIONS.iter().chain(SERIES_OPTIONS).filter(|option| matches!(option.kind, K::Color)) {
            for (theme, _) in THEMES {
                let color = default_color(option.id, theme, None).unwrap_or_else(|| panic!("{} has no default in {theme}", option.id));
                assert!(charts_rs::Color::parse(&color).is_some(), "{}: {color} is not a colour", option.id);
            }
        }
        // The default really is what the library draws with: the dark theme's title is not the light one's.
        assert_ne!(default_color("title.color", "light", None), default_color("title.color", "dark", None));
        assert_eq!(default_color("series.marker_color", "light", Some("#336699")).as_deref(), Some("#336699"));
        assert_eq!(default_color("series.marker_color", "light", None), Some(theme_background("light")));
        assert_eq!(theme_of(&style(&[("chart.theme", json!("dark"))])), "dark");
        assert_eq!(theme_of(&style(&[("chart.theme", json!("nonsense"))])), "light");
        assert_eq!(default_color("title.text", "light", None), None);
    }

    #[test]
    fn the_axes_share_the_options_they_both_have() {
        let names: Vec<&str> = shared_axis_options().iter().map(|(x, _)| x.id.trim_start_matches("x_axis.")).collect();
        for expected in ["size", "color", "show", "line_color", "line_width"] {
            assert!(names.contains(&expected), "{expected} is not shared: {names:?}");
        }
        assert!(!names.contains(&"title"), "each axis has its own title");
        assert!(!names.contains(&"min"), "only the value axis has a range");
        assert_eq!(y_axis_twin("x_axis.size"), Some("y_axis.size"));
        assert_eq!(y_axis_twin("x_axis.gap"), None);
    }

    #[test]
    fn a_series_follows_the_chart_default_until_it_says_otherwise() {
        let defaults = style(&[("series.smooth", json!(true))]);
        let mut own = BTreeMap::new();
        // Saying the same as the default is still saying it: the default may change.
        set_series_override(&mut own, "series.smooth", Some(json!(true)));
        assert_eq!(own["series.smooth"], true);
        set_series_override(&mut own, "series.smooth", Some(json!(false)));
        assert_eq!(own["series.smooth"], false, "off is kept, though off is the option's own default");
        assert_eq!(apply_series(ChartTypeV1::Line, &series_style_over(&defaults, &own))["smooth"], false);
        set_series_override(&mut own, "series.smooth", None);
        assert_eq!(apply_series(ChartTypeV1::Line, &series_style_over(&defaults, &own))["smooth"], true);
        set_series_override(&mut own, "series.unknown", Some(json!(1)));
        assert!(own.is_empty(), "what is not an option is not saved");
    }

    #[test]
    fn every_series_option_is_one_the_library_has() {
        let schema = schema();
        for option in SERIES_OPTIONS {
            let check_choices = |entry: &Value, choices: &[(&str, &str)]| {
                let known: Vec<&str> = entry["values"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
                for (value, _) in choices.iter().filter(|(value, _)| !value.is_empty()) {
                    assert!(known.contains(value), "{}: {value} is not one of the library's {known:?}", option.id);
                }
            };
            match option.maps {
                M::Series(key) => {
                    let entry = library_entry(&schema, "series", key).unwrap_or_else(|| panic!("{}: no {key}", option.id));
                    let kind = entry["type"].as_str().unwrap();
                    match option.kind {
                        K::Toggle { .. } => assert_eq!(kind, "bool", "{}", option.id),
                        K::Choice { choices, .. } => {
                            assert!(kind == "string" || kind == "enum", "{}", option.id);
                            if kind == "enum" {
                                check_choices(entry, choices);
                            }
                        }
                        other => panic!("{}: {other:?} is not expected here", option.id),
                    }
                }
                M::Symbol(key) => {
                    let entry = library_entry(&schema, "series", "symbol").expect("the library has series symbols");
                    let field = entry["fields"].as_array().unwrap().iter().find(|field| field["name"] == key);
                    let field = field.unwrap_or_else(|| panic!("{}: the library's symbol has no {key}", option.id));
                    if let K::Choice { choices, .. } = option.kind {
                        check_choices(field, choices);
                    }
                }
                M::MarkPoint(category) | M::MarkLine(category) => {
                    let table = if matches!(option.maps, M::MarkPoint(_)) { "mark_points" } else { "mark_lines" };
                    let entry = library_entry(&schema, "series", table).unwrap_or_else(|| panic!("no {table}"));
                    let field = entry["fields"].as_array().unwrap().iter().find(|field| field["name"] == "category").unwrap();
                    check_choices(field, &[(category, "")]);
                }
                other => panic!("{}: {other:?} is not a series option", option.id),
            }
        }
    }

    fn series_picture(chart_type: ChartTypeV1, pairs: &[(&str, Value)]) -> Vec<u8> {
        let mut input = crate::chart_render::sample_axis_chart();
        // An area chart has the chart's own fill, which a series can say otherwise about.
        input.style = apply(chart_type, &BTreeMap::new());
        input.series[0].style = apply_series(chart_type, &style(pairs));
        crate::chart_render::render_axis_chart_png(&input, 360.0, 240.0, 1.0).unwrap()
    }

    #[test]
    fn every_series_option_changes_the_picture() {
        for option in SERIES_OPTIONS {
            // The setting for filling an area is the one an area chart has.
            let chart_type = if option.id == "series.area_fill" { ChartTypeV1::Area } else { ChartTypeV1::Line };
            let plain = series_picture(chart_type, &[]);
            let value = match option.kind {
                K::Toggle { default } => json!(!default),
                K::Choice { choices, default } => json!(choices.iter().find(|(value, _)| *value != default).map(|(value, _)| *value).unwrap()),
                K::Number { min, max, default, .. } => json!(if (default - max).abs() > 1e-9 { max } else { min }),
                K::Color => json!("#cc0000"),
                _ => unreachable!(),
            };
            assert_ne!(plain, series_picture(chart_type, &[(option.id, value.clone())]), "{} = {value} does not change the picture", option.id);
        }
    }

    #[test]
    fn a_series_saves_only_what_differs_and_leaves_the_library_the_rest() {
        let mut saved = BTreeMap::new();
        set(&mut saved, "series.smooth", Some(json!(true)));
        set(&mut saved, "series.marker", Some(json!("circle")));
        assert_eq!(saved.len(), 1, "the default marker is not saved");
        let out = apply_series(ChartTypeV1::Line, &style(&[("series.marker", json!("none")), ("series.mark_max", json!(true)), ("series.mark_min", json!(false))]));
        assert_eq!(out["symbol"]["type"], "none");
        assert_eq!(out["mark_points"], json!([{ "category": "max" }]));
        assert!(!out.contains_key("mark_lines") && !out.contains_key("smooth"));
        assert!(apply_series(ChartTypeV1::Line, &BTreeMap::new()).is_empty());
    }

    #[test]
    fn every_option_is_one_the_library_has_and_of_a_kind_it_accepts() {
        let schema = schema();
        for option in OPTIONS {
            let (table, key) = match option.maps {
                M::Chart(key) | M::Weight(key) | M::Degrees(key) | M::NotHidden(key) | M::Margin(key) => ("base", key),
                M::YAxis(key) => ("y_axis", key),
                M::GridVisible => ("base", "grid_stroke_color"),
                M::DataLabels => ("series", "label_show"),
                M::Specific(key) => {
                    // The table of the chart type the option is for.
                    let chart_type = option.types.first().copied().unwrap_or(if option.component == Some(C::Pie) { ChartTypeV1::Pie } else { ChartTypeV1::Line });
                    (match chart_type {
                        ChartTypeV1::Pie => "pie",
                        ChartTypeV1::Bar => "bar",
                        ChartTypeV1::HorizontalBar => "horizontal_bar",
                        ChartTypeV1::Waterfall => "waterfall",
                        ChartTypeV1::Gauge => "gauge",
                        ChartTypeV1::Scatter => "scatter",
                        ChartTypeV1::Histogram => "histogram",
                        ChartTypeV1::Funnel => "funnel",
                        ChartTypeV1::Treemap => "treemap",
                        ChartTypeV1::Radar => "radar",
                        other => panic!("{}: no table for {other:?}", option.id),
                    }, key)
                }
                M::PieLabels => continue,
                M::Handled | M::Series(_) | M::Symbol(_) | M::MarkPoint(_) | M::MarkLine(_) => continue,
            };
            let entry = library_entry(&schema, table, key).unwrap_or_else(|| panic!("{}: the library has no {key} in {table}", option.id));
            let kind = entry["type"].as_str().unwrap();
            let fits = match (option.maps, option.kind) {
                (M::Weight(_), _) => kind == "string",
                (M::Margin(_), _) => kind == "margin",
                (M::Degrees(_), _) => kind == "number",
                (M::NotHidden(_), _) | (M::GridVisible, _) | (M::DataLabels, _) if kind == "bool" || kind == "color" => true,
                (_, K::Toggle { .. }) => kind == "bool",
                (_, K::Text) => kind == "string",
                (_, K::Color) => kind == "color",
                (_, K::Choice { .. }) => kind == "enum" || kind == "string" || kind == "scale",
                (_, K::Number { digits, .. }) | (_, K::OptionalNumber { digits }) => {
                    if digits == 0 { kind == "integer" || kind == "number" } else { kind == "number" }
                }
                _ => false,
            };
            assert!(fits, "{}: {key} is a {kind} in the library, which does not fit {:?}", option.id, option.kind);
            if let (K::Choice { choices, .. }, "enum") = (option.kind, kind) {
                let known: Vec<&str> = entry["values"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
                for (value, _) in choices.iter().filter(|(value, _)| !value.is_empty()) {
                    assert!(known.contains(value), "{}: {value} is not one of the library's {known:?}", option.id);
                }
            }
        }
    }
}
