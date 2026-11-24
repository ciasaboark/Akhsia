//! The settings of a chart widget: which kind of chart it is, the series it draws, and how it looks.
//!
//! A chart has no query of its own. Every series names the report query it reads and the columns
//! it takes from it, so one chart can draw data from several queries, even from several databases.
//!
//! What a series needs depends on the chart type. Each type declares its *roles*: the pieces of
//! data a series gives it, such as the categories along the x axis and the values to draw. A
//! series binds each role to a column. A type also says whether a chart may have many series or
//! only one. The look is a sparse map of style options that differ from the defaults, keyed by
//! stable option ids, so options can be added without changing the saved format.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::report_layout::{QueryColumnSourceV1, parse_query_id};

/// The kinds of chart a widget can draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChartTypeV1 {
    /// Lines over categories.
    Line,
    /// Lines over categories with the area under each filled, alone or stacked.
    Area,
    /// Vertical bars over categories.
    Bar,
    /// Horizontal bars over categories.
    HorizontalBar,
    /// How the values of a column are spread: bars counting the values that fall in each range.
    Histogram,
    /// Slices of a circle.
    Pie,
    /// Stages of a process as bars whose widths fall with their values.
    Funnel,
    /// A grid of cells coloured by their value.
    Heatmap,
    /// Rectangles whose areas are their values, packed to fill the frame.
    Treemap,
    /// Shapes on a web of axes, one for each category, that reach as far along each as its value.
    Radar,
    /// Bars that each start where the previous one ended.
    Waterfall,
    /// One number, or several, on a dial.
    Gauge,
    /// Points placed by two numbers, with an optional third for their size.
    Scatter,
}

/// The two ways a chart is laid out, which decide the settings it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChartFamilyV1 {
    /// Drawn on a category axis and one or two value axes, with a grid.
    Axis,
    /// Drawn as a circle: slices, no axes.
    Round,
    /// Drawn as a dial: one number on a scale, no axes.
    Dial,
}

/// A part of a chart the user can select and style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ChartComponentV1 {
    /// The title and subtitle.
    Title,
    /// The legend naming the series.
    Legend,
    /// The axis along the categories.
    XAxis,
    /// The axis along the values.
    YAxis,
    /// The second axis along the values, on the right, when some series use it.
    YAxisRight,
    /// The bars of a bar chart: how they stand together and their corners.
    Bars,
    /// The circle of a pie: its slices and their shape.
    Pie,
    /// The dial of a gauge: its scale, arc, pointer and segments.
    Gauge,
    /// The areas under the lines of an area chart: how solid they are and how they stand together.
    Areas,
    /// The ranges a histogram counts into: how many, how wide, and how its bars stand.
    Bins,
    /// The stages of a funnel: their order, the gap between them, and where they and their labels are.
    Funnel,
    /// The cells of a heatmap: the colours the values are shown in, and the shape of a cell.
    Heatmap,
    /// The tiles of a treemap: the gap between them.
    Treemap,
    /// The web of a radar chart: its shape, its rings, and how solid the shapes are.
    Radar,
    /// The points of a scatter chart: their size, the trend line through them and the plots beside them.
    Scatter,
    /// The axis along the bottom of a scatter chart, which is a scale of numbers like the one up the side.
    XValueAxis,
    /// The grid lines behind the data.
    Grid,
    /// The labels written on the data.
    DataLabels,
}

impl ChartComponentV1 {
    /// Stable id of the component, used in selections.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Legend => "legend",
            Self::XAxis => "x_axis",
            Self::YAxis => "y_axis",
            Self::YAxisRight => "y_axis_right",
            Self::Bars => "bars",
            Self::Areas => "areas",
            Self::Bins => "bins",
            Self::Funnel => "funnel",
            Self::Heatmap => "heatmap",
            Self::Treemap => "treemap",
            Self::Radar => "radar",
            Self::Pie => "pie",
            Self::Gauge => "gauge",
            Self::Scatter => "scatter",
            Self::XValueAxis => "x_value_axis",
            Self::Grid => "grid",
            Self::DataLabels => "data_labels",
        }
    }

    /// Finds a component by its id.
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        [Self::Title, Self::Legend, Self::XAxis, Self::YAxis, Self::YAxisRight, Self::Bars, Self::Areas, Self::Bins, Self::Funnel, Self::Heatmap, Self::Treemap, Self::Radar, Self::Pie, Self::Gauge, Self::Scatter, Self::XValueAxis, Self::Grid, Self::DataLabels]
            .into_iter()
            .find(|component| component.id() == id)
    }

    /// The name shown to the user.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Legend => "Legend",
            Self::XAxis => "X Axis",
            Self::YAxis => "Y Axis",
            Self::YAxisRight => "Y Axis (Right)",
            Self::Bars => "Bars",
            Self::Areas => "Areas",
            Self::Bins => "Bins",
            Self::Funnel => "Funnel",
            Self::Heatmap => "Heatmap",
            Self::Treemap => "Treemap",
            Self::Radar => "Radar",
            Self::Pie => "Pie",
            Self::Gauge => "Gauge",
            Self::Scatter => "Points",
            Self::XValueAxis => "X Axis",
            Self::Grid => "Grid",
            Self::DataLabels => "Data Labels",
        }
    }
}

/// How many series a chart of one type can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SeriesLimitV1 {
    /// Any number of series, each drawn on the same chart.
    Many,
    /// Exactly one series; the chart is about one set of data.
    One,
}

/// What kind of column a role takes, so a dialog can offer only the ones that make sense.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoleColumnV1 {
    /// Any column.
    Any,
    /// Columns that hold numbers.
    Numeric,
}

/// One piece of data a series gives a chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChartRoleV1 {
    /// Stable id the role is saved under.
    pub(crate) id: &'static str,
    /// The name shown to the user.
    pub(crate) label: &'static str,
    /// What the role takes.
    pub(crate) column: RoleColumnV1,
    /// Whether a series must have this role to be drawn.
    pub(crate) required: bool,
    /// What the role is for, in a few words.
    pub(crate) hint: &'static str,
    /// Whether the role takes several columns, in an order the user sets, and not just one.
    pub(crate) multiple: bool,
}

/// The role holding the labels along the x axis.
pub(crate) const ROLE_CATEGORIES: &str = "categories";
/// The role holding the numbers to draw.
pub(crate) const ROLE_VALUES: &str = "values";
/// The role whose distinct values each make a series out of the values.
pub(crate) const ROLE_SPLIT_BY: &str = "split_by";

/// The role holding the rows of a heatmap: one row for each different value.
pub(crate) const ROLE_ROWS: &str = "rows";

/// The role holding which steps of a waterfall are totals.
pub(crate) const ROLE_TOTAL: &str = "total";

/// The role holding how big each point of a scatter chart is, which makes it a bubble chart.
pub(crate) const ROLE_SIZE: &str = "size";

/// The role holding the labels of slices.
pub(crate) const ROLE_LABELS: &str = "labels";

/// The roles of a chart with one value for each label, such as the slices of a pie.
const LABEL_VALUE_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_LABELS, label: "Labels", column: RoleColumnV1::Any, required: true, hint: "The name of each slice", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Values", column: RoleColumnV1::Any, required: true, hint: "The numbers to draw; anything else can only be counted", multiple: false },
];

/// The roles of a chart that is one series over categories, with nothing to split.
const SINGLE_CATEGORY_VALUE_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_CATEGORIES, label: "Categories", column: RoleColumnV1::Any, required: true, hint: "The labels along the x axis", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Values", column: RoleColumnV1::Any, required: true, hint: "The change at each step; anything else can only be counted", multiple: false },
    ChartRoleV1 { id: ROLE_TOTAL, label: "Total", column: RoleColumnV1::Any, required: false, hint: "A yes or no column: yes makes the bar a total, which shows the running sum", multiple: false },
];

/// The components of a chart drawn on axes, with a legend for its several series.
const AXIS_CHART_COMPONENTS: &[ChartComponentV1] = &[
    ChartComponentV1::Title,
    ChartComponentV1::Legend,
    ChartComponentV1::XAxis,
    ChartComponentV1::YAxis,
    ChartComponentV1::Grid,
    ChartComponentV1::DataLabels,
];

/// The components of an area chart: those of a line chart, with its areas.
const AREA_CHART_COMPONENTS: &[ChartComponentV1] = &[
    ChartComponentV1::Title,
    ChartComponentV1::Legend,
    ChartComponentV1::XAxis,
    ChartComponentV1::YAxis,
    ChartComponentV1::Areas,
    ChartComponentV1::Grid,
    ChartComponentV1::DataLabels,
];

/// The roles of an area chart: lines over categories, each with its area.
const AREA_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_CATEGORIES, label: "X axis", column: RoleColumnV1::Any, required: true, hint: "The labels along the bottom", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Y axis", column: RoleColumnV1::Any, required: true, hint: "The numbers to draw; anything else can only be counted", multiple: false },
    ChartRoleV1 { id: ROLE_SPLIT_BY, label: "Group by", column: RoleColumnV1::Any, required: false, hint: "Draw one area for each different value", multiple: true },
];

/// The components of a histogram: the axes, the bins it counts into, and a legend for several samples.
const HISTOGRAM_COMPONENTS: &[ChartComponentV1] = &[
    ChartComponentV1::Title,
    ChartComponentV1::Legend,
    ChartComponentV1::XAxis,
    ChartComponentV1::YAxis,
    ChartComponentV1::Bins,
    ChartComponentV1::Grid,
];

/// The roles of a histogram: the numbers whose spread it shows, which are all there is to draw.
const HISTOGRAM_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_VALUES, label: "Values", column: RoleColumnV1::Numeric, required: true, hint: "The numbers to count into ranges; every row is one value", multiple: false },
    ChartRoleV1 { id: ROLE_SPLIT_BY, label: "Group by", column: RoleColumnV1::Any, required: false, hint: "Draw a histogram of its own for each different value", multiple: true },
];

/// The roles of a funnel: the name of each stage, and how much it holds.
const FUNNEL_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_LABELS, label: "Stages", column: RoleColumnV1::Any, required: true, hint: "The name of each stage", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Values", column: RoleColumnV1::Any, required: true, hint: "How much each stage holds; anything else can only be counted", multiple: false },
];

/// The components of a funnel: it has no axes, a legend that names its stages, and the labels written on them.
const FUNNEL_COMPONENTS: &[ChartComponentV1] = &[ChartComponentV1::Title, ChartComponentV1::Legend, ChartComponentV1::Funnel, ChartComponentV1::DataLabels];

/// The roles of a radar chart: what makes the axes of its web, the number on each, and the shapes.
const RADAR_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_CATEGORIES, label: "Axes", column: RoleColumnV1::Any, required: true, hint: "One axis of the web for each different value", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Values", column: RoleColumnV1::Any, required: true, hint: "How far each shape reaches along an axis; anything else can only be counted", multiple: false },
    ChartRoleV1 { id: ROLE_SPLIT_BY, label: "Group by", column: RoleColumnV1::Any, required: false, hint: "Draw one shape for each different value", multiple: true },
];

/// The components of a radar chart: the labels of its rings, and its web.
const RADAR_COMPONENTS: &[ChartComponentV1] = &[ChartComponentV1::Title, ChartComponentV1::Legend, ChartComponentV1::YAxis, ChartComponentV1::Radar];

/// The roles of a treemap: the name of each tile, and how much it holds, which is its area.
const TREEMAP_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_LABELS, label: "Tiles", column: RoleColumnV1::Any, required: true, hint: "The name of each tile", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Values", column: RoleColumnV1::Any, required: true, hint: "How much each tile holds, which is its area; anything else can only be counted", multiple: false },
];

/// The components of a treemap: no axes, a legend that names its tiles, and the tiles themselves.
const TREEMAP_COMPONENTS: &[ChartComponentV1] = &[ChartComponentV1::Title, ChartComponentV1::Legend, ChartComponentV1::Treemap];

/// The roles of a heatmap: what makes the columns and the rows of its grid, and the value in each cell.
const HEATMAP_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_CATEGORIES, label: "Columns", column: RoleColumnV1::Any, required: true, hint: "One column of the grid for each different value", multiple: false },
    ChartRoleV1 { id: ROLE_ROWS, label: "Rows", column: RoleColumnV1::Any, required: true, hint: "One row of the grid for each different value", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Values", column: RoleColumnV1::Any, required: true, hint: "The number in each cell; the rows of a cell are added up, and anything but numbers can only be counted", multiple: false },
];

/// The components of a heatmap: its two axes of labels and its cells. It has one series, so no legend.
const HEATMAP_COMPONENTS: &[ChartComponentV1] = &[ChartComponentV1::Title, ChartComponentV1::XAxis, ChartComponentV1::YAxis, ChartComponentV1::Heatmap];

/// The components of a chart without axes.
const ROUND_CHART_COMPONENTS: &[ChartComponentV1] =
    &[ChartComponentV1::Title, ChartComponentV1::Legend, ChartComponentV1::Pie, ChartComponentV1::DataLabels];

/// The roles of a scatter chart: where each point is, and optionally how big it is and which set it is in.
const SCATTER_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_CATEGORIES, label: "X axis", column: RoleColumnV1::Numeric, required: true, hint: "The number that puts each point along the bottom", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Y axis", column: RoleColumnV1::Numeric, required: true, hint: "The number that puts each point up the side", multiple: false },
    ChartRoleV1 { id: ROLE_SIZE, label: "Size", column: RoleColumnV1::Numeric, required: false, hint: "A number that sets how big each point is, which makes a bubble chart", multiple: false },
    ChartRoleV1 { id: ROLE_SPLIT_BY, label: "Group by", column: RoleColumnV1::Any, required: false, hint: "Draw a set of points, in a colour of its own, for each different value", multiple: true },
];

/// The components of a scatter chart: a scale of numbers on each axis, a legend for its sets of points.
const SCATTER_COMPONENTS: &[ChartComponentV1] = &[
    ChartComponentV1::Title,
    ChartComponentV1::Legend,
    ChartComponentV1::XValueAxis,
    ChartComponentV1::YAxis,
    ChartComponentV1::Scatter,
    ChartComponentV1::Grid,
];

/// The roles of a gauge: the number its dial shows. Rows are combined into it.
const GAUGE_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_VALUES, label: "Value", column: RoleColumnV1::Any, required: true, hint: "The number the dial shows; the rows are combined into it, and anything but numbers can only be counted", multiple: false },
];

/// The components of a gauge: it has no axes or grid, and a legend that names its pointers.
const GAUGE_COMPONENTS: &[ChartComponentV1] = &[ChartComponentV1::Title, ChartComponentV1::Legend, ChartComponentV1::Gauge, ChartComponentV1::DataLabels];

/// The components of a bar chart: those of a line chart, with its bars in place of its lines.
const BAR_CHART_COMPONENTS: &[ChartComponentV1] = &[
    ChartComponentV1::Title,
    ChartComponentV1::Legend,
    ChartComponentV1::XAxis,
    ChartComponentV1::YAxis,
    ChartComponentV1::Bars,
    ChartComponentV1::Grid,
    ChartComponentV1::DataLabels,
];

/// The components of a chart drawn on axes that is a single series, so has no legend to show.
const SINGLE_SERIES_AXIS_COMPONENTS: &[ChartComponentV1] = &[
    ChartComponentV1::Title,
    ChartComponentV1::XAxis,
    ChartComponentV1::YAxis,
    ChartComponentV1::Bars,
    ChartComponentV1::Grid,
    ChartComponentV1::DataLabels,
];

/// The roles of the cartesian charts: lines and bars over categories.
const CATEGORY_VALUE_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_CATEGORIES, label: "X axis", column: RoleColumnV1::Any, required: true, hint: "The labels along the bottom", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Y axis", column: RoleColumnV1::Any, required: true, hint: "The numbers to draw; anything else can only be counted", multiple: false },
    ChartRoleV1 { id: ROLE_SPLIT_BY, label: "Group by", column: RoleColumnV1::Any, required: false, hint: "Draw one line for each different value", multiple: true },
];

/// The roles of a bar chart, whose categories are along the bottom.
const BAR_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_CATEGORIES, label: "X axis", column: RoleColumnV1::Any, required: true, hint: "The labels along the bottom", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Y axis", column: RoleColumnV1::Any, required: true, hint: "The numbers to draw; anything else can only be counted", multiple: false },
    ChartRoleV1 { id: ROLE_SPLIT_BY, label: "Group by", column: RoleColumnV1::Any, required: false, hint: "Draw one bar for each different value", multiple: true },
];

/// The roles of a horizontal bar chart, whose categories are down the side.
const HORIZONTAL_BAR_ROLES: &[ChartRoleV1] = &[
    ChartRoleV1 { id: ROLE_CATEGORIES, label: "Categories", column: RoleColumnV1::Any, required: true, hint: "The labels down the side", multiple: false },
    ChartRoleV1 { id: ROLE_VALUES, label: "Values", column: RoleColumnV1::Any, required: true, hint: "The numbers to draw; anything else can only be counted", multiple: false },
    ChartRoleV1 { id: ROLE_SPLIT_BY, label: "Group by", column: RoleColumnV1::Any, required: false, hint: "Draw one bar for each different value", multiple: true },
];

impl ChartTypeV1 {
    /// The chart types the user can choose, in the order they are offered.
    ///
    /// The others are described (their roles, components and series limit) so they can be offered
    /// as soon as they can be drawn; until then they are not in this list.
    pub(crate) fn all() -> &'static [ChartTypeV1] {
        &[Self::Line, Self::Area, Self::Bar, Self::HorizontalBar, Self::Histogram, Self::Pie, Self::Funnel, Self::Heatmap, Self::Treemap, Self::Radar, Self::Waterfall, Self::Gauge, Self::Scatter]
    }

    /// The name shown to the user.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Line => "Line Chart",
            Self::Area => "Area Chart",
            Self::Bar => "Bar Chart",
            Self::HorizontalBar => "Horizontal Bar Chart",
            Self::Histogram => "Histogram",
            Self::Pie => "Pie Chart",
            Self::Funnel => "Funnel Chart",
            Self::Heatmap => "Heatmap",
            Self::Treemap => "Treemap",
            Self::Radar => "Radar Chart",
            Self::Waterfall => "Waterfall Chart",
            Self::Gauge => "Gauge Chart",
            Self::Scatter => "Scatter Chart",
        }
    }

    /// What one series of this chart is called, as in "Add Line Series".
    pub(crate) fn series_name(self) -> &'static str {
        match self {
            Self::Line => "Line Series",
            Self::Area => "Area Series",
            Self::Bar | Self::HorizontalBar => "Bar Series",
            Self::Histogram => "Histogram Series",
            Self::Pie => "Pie Ring",
            Self::Funnel => "Funnel Series",
            Self::Heatmap => "Heatmap Series",
            Self::Treemap => "Treemap Series",
            Self::Radar => "Radar Series",
            Self::Waterfall => "Waterfall Series",
            Self::Gauge => "Gauge Value",
            Self::Scatter => "Scatter Series",
        }
    }

    /// Whether the chart takes many series or one.
    pub(crate) fn series_limit(self) -> SeriesLimitV1 {
        match self {
            Self::Line | Self::Area | Self::Bar | Self::HorizontalBar | Self::Histogram | Self::Radar | Self::Pie | Self::Gauge | Self::Scatter => SeriesLimitV1::Many,
            Self::Waterfall | Self::Funnel | Self::Heatmap | Self::Treemap => SeriesLimitV1::One,
        }
    }

    /// Whether the chart is drawn on axes, or round. Which settings a part of a chart has, and what
    /// its panels offer, follow from this.
    pub(crate) fn family(self) -> ChartFamilyV1 {
        match self {
            Self::Line | Self::Area | Self::Bar | Self::HorizontalBar | Self::Histogram | Self::Heatmap | Self::Radar | Self::Waterfall | Self::Scatter => ChartFamilyV1::Axis,
            Self::Pie | Self::Funnel | Self::Treemap => ChartFamilyV1::Round,
            Self::Gauge => ChartFamilyV1::Dial,
        }
    }

    /// What one entry of a series is: a line, a bar or a slice, as one and as many.
    pub(crate) fn entry_noun(self) -> (&'static str, &'static str) {
        match self {
            Self::Line => ("line", "lines"),
            Self::Area => ("area", "areas"),
            Self::Histogram => ("histogram", "histograms"),
            Self::Bar | Self::HorizontalBar | Self::Waterfall => ("bar", "bars"),
            Self::Pie => ("slice", "slices"),
            Self::Funnel => ("stage", "stages"),
            Self::Heatmap => ("cell", "cells"),
            Self::Treemap => ("tile", "tiles"),
            Self::Radar => ("shape", "shapes"),
            Self::Gauge => ("value", "values"),
            Self::Scatter => ("point set", "point sets"),
        }
    }

    /// What the group of series in the tree is called: a pie's series are its rings.
    pub(crate) fn series_group_label(self) -> &'static str {
        // A funnel has one series, whose entries are its stages.
        if self == Self::Funnel {
            return "Stages";
        }
        if self == Self::Treemap {
            return "Tiles";
        }
        match self.family() {
            ChartFamilyV1::Axis => "Series",
            ChartFamilyV1::Round => "Rings",
            ChartFamilyV1::Dial => "Values",
        }
    }

    /// The role that says where each point or slice is: the categories along the axis, or the names
    /// of the slices.
    pub(crate) fn category_role(self) -> &'static str {
        // A histogram has no categories: the numbers it counts are all it draws.
        if self == Self::Histogram {
            return ROLE_VALUES;
        }
        match self.family() {
            ChartFamilyV1::Axis => ROLE_CATEGORIES,
            ChartFamilyV1::Round => ROLE_LABELS,
            // A dial has nothing along an axis or around a circle: only its value.
            ChartFamilyV1::Dial => ROLE_VALUES,
        }
    }

    /// The role whose values make the entries of a series: one line for each value of the group
    /// column, or one slice for each value of the labels column.
    pub(crate) fn entry_role(self) -> &'static str {
        match self.family() {
            ChartFamilyV1::Axis => ROLE_SPLIT_BY,
            ChartFamilyV1::Round => ROLE_LABELS,
            ChartFamilyV1::Dial => ROLE_VALUES,
        }
    }

    /// How rows that share a category are combined when a series does not say. A pie has one slice
    /// for each label, so rows with the same label have to become one.
    pub(crate) fn default_summary(self) -> ChartSummaryV1 {
        match self.family() {
            // The rows that share a cell of a heatmap are one value.
            ChartFamilyV1::Axis if self == Self::Heatmap => ChartSummaryV1::Sum,
            ChartFamilyV1::Axis => ChartSummaryV1::AsIs,
            ChartFamilyV1::Round | ChartFamilyV1::Dial => ChartSummaryV1::Sum,
        }
    }

    /// The roles a series of this chart has, in the order they are asked for.
    pub(crate) fn roles(self) -> &'static [ChartRoleV1] {
        match self {
            Self::Line => CATEGORY_VALUE_ROLES,
            Self::Area => AREA_ROLES,
            Self::Bar => BAR_ROLES,
            Self::HorizontalBar => HORIZONTAL_BAR_ROLES,
            Self::Histogram => HISTOGRAM_ROLES,
            Self::Pie => LABEL_VALUE_ROLES,
            Self::Funnel => FUNNEL_ROLES,
            Self::Heatmap => HEATMAP_ROLES,
            Self::Treemap => TREEMAP_ROLES,
            Self::Radar => RADAR_ROLES,
            Self::Waterfall => SINGLE_CATEGORY_VALUE_ROLES,
            Self::Gauge => GAUGE_ROLES,
            Self::Scatter => SCATTER_ROLES,
        }
    }

    /// The parts of the chart the user can select, in the order they are listed.
    pub(crate) fn components(self) -> &'static [ChartComponentV1] {
        match self {
            Self::Line => AXIS_CHART_COMPONENTS,
            Self::Area => AREA_CHART_COMPONENTS,
            Self::Bar | Self::HorizontalBar => BAR_CHART_COMPONENTS,
            Self::Histogram => HISTOGRAM_COMPONENTS,
            Self::Pie => ROUND_CHART_COMPONENTS,
            Self::Funnel => FUNNEL_COMPONENTS,
            Self::Heatmap => HEATMAP_COMPONENTS,
            Self::Treemap => TREEMAP_COMPONENTS,
            Self::Radar => RADAR_COMPONENTS,
            Self::Waterfall => SINGLE_SERIES_AXIS_COMPONENTS,
            Self::Gauge => GAUGE_COMPONENTS,
            Self::Scatter => SCATTER_COMPONENTS,
        }
    }

    /// Finds one of this type's roles by id.
    #[cfg(test)]
    pub(crate) fn role(self, id: &str) -> Option<&'static ChartRoleV1> {
        self.roles().iter().find(|role| role.id == id)
    }
}

/// The order the slices of a ring are in, going clockwise from the start angle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChartSliceOrderV1 {
    /// The biggest first, which reads best.
    #[default]
    ValueDescending,
    /// The smallest first.
    ValueAscending,
    /// By label, A to Z: numbers by value, dates by when they are, and text by its characters.
    LabelAscending,
    /// By label, Z to A.
    LabelDescending,
    /// As the labels first appear in the data.
    AsInData,
}

impl ChartSliceOrderV1 {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Every order, in the order they are offered.
    pub(crate) const ALL: [Self; 5] = [Self::ValueDescending, Self::ValueAscending, Self::LabelAscending, Self::LabelDescending, Self::AsInData];

    /// The name shown to the user.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::ValueDescending => "Biggest first",
            Self::ValueAscending => "Smallest first",
            Self::LabelAscending => "Label, A to Z",
            Self::LabelDescending => "Label, Z to A",
            Self::AsInData => "As in the data",
        }
    }
}

/// Which side's value axis a series is drawn against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChartYAxisV1 {
    /// The axis on the left, which every series used before there was a choice.
    #[default]
    Left,
    /// The axis on the right.
    Right,
}

impl ChartYAxisV1 {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Both sides, in the order they are offered.
    pub(crate) const ALL: [Self; 2] = [Self::Left, Self::Right];

    /// The name shown to the user.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}

/// What decides which lines of a grouped series are kept when it shows only some of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChartRankV1 {
    /// The highest value the line ever reaches, so one that stays low and then jumps is kept.
    #[default]
    Highest,
    /// The sum of its values, which favours lines that are large throughout.
    Total,
    /// Its last value in the data, for who is on top now.
    Latest,
}

impl ChartRankV1 {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Every way of ranking, in the order they are offered.
    pub(crate) const ALL: [Self; 3] = [Self::Highest, Self::Total, Self::Latest];

    /// The name shown to the user.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Highest => "Highest value",
            Self::Total => "Total",
            Self::Latest => "Latest value",
        }
    }
}

/// How the rows that share a category (and split value) are combined into one point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChartSummaryV1 {
    /// Every row is a point of its own.
    #[default]
    AsIs,
    /// The values are added up.
    Sum,
    /// The mean of the values.
    Average,
    /// The smallest value.
    Min,
    /// The largest value.
    Max,
    /// How many rows there are.
    Count,
}

impl ChartSummaryV1 {
    /// Every choice, in the order they are offered.
    pub(crate) const ALL: [Self; 6] = [Self::AsIs, Self::Sum, Self::Average, Self::Min, Self::Max, Self::Count];

    /// Whether this is the default, so it is not written.
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::AsIs
    }

    /// The name shown to the user.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::AsIs => "As is",
            Self::Sum => "Sum",
            Self::Average => "Average",
            Self::Min => "Minimum",
            Self::Max => "Maximum",
            Self::Count => "Count",
        }
    }
}

/// What a filter lists: the values that are drawn, or the values that are not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FilterModeV1 {
    /// Only the rows whose value is listed are drawn. A value that is not listed, such as one that
    /// turns up later, is left out.
    #[default]
    Only,
    /// Every row is drawn except those whose value is listed. A value that turns up later is drawn.
    Except,
}

/// The style option holding the text put before the labels along the x axis.
pub(crate) const STYLE_X_PREFIX: &str = "x_axis.prefix";
/// The style option holding the text put after the labels along the x axis.
pub(crate) const STYLE_X_SUFFIX: &str = "x_axis.suffix";
/// The style option holding the text put before the labels along the y axis.
pub(crate) const STYLE_Y_PREFIX: &str = "y_axis.prefix";
/// The style option holding the text put after the labels along the y axis.
pub(crate) const STYLE_Y_SUFFIX: &str = "y_axis.suffix";

/// What a blank (null) value is called in a filter's list.
pub(crate) const BLANK_VALUE: &str = "(blank)";

/// A filter on one column of a series' query: which of its values are drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ChartFilterV1 {
    /// The column the filter looks at.
    pub(crate) column: QueryColumnSourceV1,
    /// Whether `values` are the ones kept or the ones left out.
    #[serde(default)]
    pub(crate) mode: FilterModeV1,
    /// The listed values, as text; a blank is [`BLANK_VALUE`].
    #[serde(default)]
    pub(crate) values: Vec<String>,
    /// Rules a value has to pass first. The list of values then applies to what passed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rules: Option<FilterRulesV1>,
}

/// What a rule on text compares with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TextOpV1 {
    Equals,
    NotEquals,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
}

/// What a rule on numbers asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NumberOpV1 {
    Equals,
    NotEquals,
    Greater,
    Less,
    Between,
    /// The `value` largest, counting every row that ties with the last.
    Top,
    /// The `value` smallest, counting every row that ties with the last.
    Bottom,
    AboveAverage,
    BelowAverage,
}

/// What a rule on dates asks. The relative ones are worked out on the day the chart is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DateOpV1 {
    Equals,
    Before,
    After,
    Between,
    Yesterday,
    Today,
    Tomorrow,
    LastWeek,
    ThisWeek,
    NextWeek,
    LastMonth,
    ThisMonth,
    NextMonth,
    LastQuarter,
    ThisQuarter,
    NextQuarter,
    LastYear,
    ThisYear,
    NextYear,
    YearToDate,
    /// The day of the week, in `number` (1 is Monday).
    DayOfWeek,
    /// The month, in `number` (1 is January).
    Month,
    /// The day of the month, in `number`.
    DayOfMonth,
}

/// What a rule on times of day asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TimeOpV1 {
    Equals,
    NotEquals,
    Greater,
    Less,
    Between,
}

/// One rule a value is tested with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum FilterRuleV1 {
    Text {
        op: TextOpV1,
        #[serde(default)]
        value: String,
        #[serde(default)]
        ignore_case: bool,
    },
    Number {
        op: NumberOpV1,
        /// What is compared with, the lower end of a range, or how many for top and bottom.
        #[serde(default)]
        value: f64,
        /// The upper end of a range.
        #[serde(default)]
        upper: f64,
        /// Whether a value equal to `value` passes a greater or less than rule, or the lower end of a range.
        #[serde(default)]
        low_inclusive: bool,
        /// Whether a value equal to `upper` passes a range.
        #[serde(default)]
        high_inclusive: bool,
    },
    Date {
        op: DateOpV1,
        /// A day as `YYYY-MM-DD`; the first of a range.
        #[serde(default)]
        from: String,
        /// The last day of a range.
        #[serde(default)]
        to: String,
        #[serde(default)]
        number: u32,
    },
    Time {
        op: TimeOpV1,
        /// A time as `HH:MM` or `HH:MM:SS`; the first of a range.
        #[serde(default)]
        from: String,
        #[serde(default)]
        to: String,
    },
    /// Whether the value is blank (or, with `blank` false, is not).
    Blank { blank: bool },
    /// A true or false value.
    Boolean { value: bool },
}

/// A filter's rules and how they combine.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct FilterRulesV1 {
    /// Whether a value passes when it passes any one rule, and not all of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) any: bool,
    #[serde(default)]
    pub(crate) rules: Vec<FilterRuleV1>,
}

impl ChartFilterV1 {
    /// Whether the filter has rules to apply.
    pub(crate) fn has_rules(&self) -> bool {
        self.rules.as_ref().is_some_and(|rules| !rules.rules.is_empty())
    }

    /// Whether a row with this value (`None` for blank) is drawn.
    pub(crate) fn passes(&self, value: Option<&str>) -> bool {
        let value = value.unwrap_or(BLANK_VALUE);
        let listed = self.values.iter().any(|listed| listed == value);
        match self.mode {
            FilterModeV1::Only => listed,
            FilterModeV1::Except => !listed,
        }
    }

    /// Whether the filter lets every row through.
    pub(crate) fn is_open(&self) -> bool {
        self.mode == FilterModeV1::Except && self.values.is_empty() && !self.has_rules()
    }
}

/// How one entry of a series is drawn where that differs from the series. An entry is one thing a
/// series draws: a line for each group value, or a single one when the series has no group.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ChartEntryV1 {
    /// What the legend calls the entry instead of its group values. Empty uses them.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) name: String,
    /// Whether the entry is left out of the chart. It keeps its colour and style, and its colour
    /// stays taken, so showing it again brings it back as it was and nothing else changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) hidden: bool,
    /// The colour of the entry, as `#rrggbb`. Without one it takes the next colour no entry uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) color: Option<String>,
    /// How the entry is drawn where that differs from its series, by option id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) style: BTreeMap<String, Value>,
}

impl ChartSeriesV1 {
    /// Takes the styling off one entry, as [`ChartObjectV1::reset_entry_style`] says.
    pub(crate) fn reset_entry_style(&mut self, key: &str) {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.color = None;
            entry.style.clear();
            if entry.is_empty() {
                self.entries.remove(key);
            }
        }
        if key.is_empty() {
            // The colour of a series without a group is kept on the series itself in older files.
            self.color = None;
        }
    }

    /// Takes the styling off the series and all of its entries, keeping names and what is hidden.
    pub(crate) fn reset_style(&mut self) {
        self.style.clear();
        self.color = None;
        let keys: Vec<String> = self.entries.keys().cloned().collect();
        for key in keys {
            self.reset_entry_style(&key);
        }
    }
}

impl ChartEntryV1 {
    /// Whether the entry says nothing, so it need not be kept.
    pub(crate) fn is_empty(&self) -> bool {
        self.name.is_empty() && !self.hidden && self.color.is_none() && self.style.is_empty()
    }
}

fn is_zero(count: &usize) -> bool {
    *count == 0
}

/// One series of a chart: the query and columns it reads, and how its rows are combined.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ChartSeriesV1 {
    /// Stable id of this series within the chart.
    pub(crate) id: String,
    /// A name that replaces the one the series gets from its data: the group values when it is
    /// grouped, and the name of the values column when it is not. Empty uses that name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) name: String,
    /// UUID of the report query the series reads, as text. Anything that is not the UUID of a
    /// current query leaves the series without data.
    #[serde(default)]
    pub(crate) query_id: String,
    /// The column bound to each role, by role id. A role holds a list so that chart types with a
    /// role that takes several columns need no change to the saved format.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) roles: BTreeMap<String, Vec<QueryColumnSourceV1>>,
    /// How rows that share a category are combined.
    #[serde(default, skip_serializing_if = "ChartSummaryV1::is_default")]
    pub(crate) summary: ChartSummaryV1,
    /// Filters that choose which rows of the query are drawn. A row has to pass all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) filters: Vec<ChartFilterV1>,
    /// How the values of a role's column are shown, by role id: its data type and format. A role
    /// with none shows its column as the application formats that column's type.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) formats: BTreeMap<String, crate::formatting::ColumnDataFormatV1>,
    /// What differs for single entries of the series, by the entry's key: the group values it is
    /// for, joined with " \u{b7} ", and empty for a series without a group. They are kept by value,
    /// not by position, so a value that appears or goes away does not disturb the others, and one
    /// that is missing today keeps its settings for when it returns.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) entries: BTreeMap<String, ChartEntryV1>,
    /// How many of the series' entries are drawn, the best ones by [`Self::rank_by`]; zero draws
    /// them all. The others are left out as if they were not in the data.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) entry_limit: usize,
    /// Which value axis the series is drawn against. Files from before there was a choice have none
    /// and use the left.
    #[serde(default, skip_serializing_if = "ChartYAxisV1::is_default")]
    pub(crate) y_axis: ChartYAxisV1,
    /// What the entries are ranked by when only some are drawn.
    #[serde(default, skip_serializing_if = "ChartRankV1::is_default")]
    pub(crate) rank_by: ChartRankV1,
    /// The order of the slices of a ring, for a chart that has them.
    #[serde(default, skip_serializing_if = "ChartSliceOrderV1::is_default")]
    pub(crate) slice_order: ChartSliceOrderV1,
    /// Whether the series is left out of the chart. It keeps its settings, so showing it again
    /// brings it back as it was.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) hidden: bool,
    /// The colour of the series' first entry, from before entries had colours of their own. Nothing
    /// sets it now, and an entry's own colour wins over it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) color: Option<String>,
    /// How the series' lines are drawn where that differs from the default, by option id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) style: BTreeMap<String, Value>,
}

impl ChartSeriesV1 {
    /// Returns the UUID of the query this series reads, if the stored value is one.
    pub(crate) fn query_uuid(&self) -> Option<uuid::Uuid> {
        parse_query_id(&self.query_id)
    }

    /// Returns the key the series' data is stored under in render plans: the UUID as text.
    ///
    /// Empty when the stored value is not a UUID, which no query data is stored under.
    pub(crate) fn query_key(&self) -> String {
        self.query_uuid().map(|uuid| uuid.to_string()).unwrap_or_default()
    }

    /// Returns the first column bound to a role.
    pub(crate) fn column(&self, role: &str) -> Option<&QueryColumnSourceV1> {
        self.roles.get(role).and_then(|columns| columns.first())
    }

    /// Returns the columns bound to a role, in order.
    pub(crate) fn columns(&self, role: &str) -> &[QueryColumnSourceV1] {
        self.roles.get(role).map_or(&[], Vec::as_slice)
    }

    /// Binds a role to a list of columns; an empty list clears it.
    pub(crate) fn set_columns(&mut self, role: &str, columns: Vec<QueryColumnSourceV1>) {
        if columns.is_empty() {
            self.roles.remove(role);
        } else {
            self.roles.insert(role.to_string(), columns);
        }
    }

    /// Binds a role to one column, or clears it with `None`.
    #[cfg(test)]
    pub(crate) fn set_column(&mut self, role: &str, column: Option<QueryColumnSourceV1>) {
        match column {
            Some(column) => {
                self.roles.insert(role.to_string(), vec![column]);
            }
            None => {
                self.roles.remove(role);
            }
        }
    }

    /// Whether the series has a query and every role its chart type requires.
    pub(crate) fn is_complete(&self, chart_type: ChartTypeV1) -> bool {
        self.query_uuid().is_some()
            && chart_type
                .roles()
                .iter()
                .filter(|role| role.required)
                .all(|role| self.roles.get(role.id).is_some_and(|columns| !columns.is_empty()))
    }
}

impl ChartSeriesV1 {
    /// Whether the series is made of several entries listed under it: the lines of a group, or the
    /// slices of a ring. A line chart's series without a group is one entry and has none to list.
    pub(crate) fn has_entry_rows(&self, chart_type: ChartTypeV1) -> bool {
        match chart_type.family() {
            ChartFamilyV1::Axis => !self.columns(chart_type.entry_role()).is_empty(),
            ChartFamilyV1::Round => true,
            // One dial is one number; there is nothing to list under it.
            ChartFamilyV1::Dial => false,
        }
    }
}

/// The colours a new series is given, in turn, so a chart starts out with colours that go well
/// together and print clearly. The user changes a series' colour in its own panel.
pub(crate) const SERIES_PALETTE: [&str; 8] =
    ["#4c78a8", "#f58518", "#54a24b", "#e45756", "#72b7b2", "#b279a2", "#eeca3b", "#9d755d"];

/// A chart widget.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ChartObjectV1 {
    /// Which kind of chart to draw; unset until the user chooses one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chart_type: Option<ChartTypeV1>,
    /// The series, in the order they are drawn and listed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) series: Vec<ChartSeriesV1>,
    /// Style options that differ from the defaults, by option id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) style: BTreeMap<String, Value>,
    /// How lines are drawn where a series does not say otherwise, by option id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) series_style: BTreeMap<String, Value>,
    /// The colour behind the chart, as `#rrggbb` or `#rrggbbaa`. Unset leaves the theme's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) background_color: Option<String>,
    /// A line drawn around the chart's frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) border: Option<super::report_layout::StrokeV1>,
}

impl ChartObjectV1 {
    /// Returns a text style option, or an empty text when it is not set.
    pub(crate) fn style_text(&self, option: &str) -> String {
        self.style.get(option).and_then(Value::as_str).unwrap_or_default().to_string()
    }

    /// Sets a text style option. Empty text clears it, so only what differs from the default is saved.
    #[cfg(test)]
    pub(crate) fn set_style_text(&mut self, option: &str, text: &str) {
        if text.is_empty() {
            self.style.remove(option);
        } else {
            self.style.insert(option.to_string(), Value::String(text.to_string()));
        }
    }

    /// Whether the chart has nothing bound to a query, which is how a template's chart is.
    #[cfg(test)]
    pub(crate) fn is_unbound(&self) -> bool {
        self.series.is_empty()
    }

    /// Whether another series can be added: always for a chart type that takes many, and only
    /// while there is none for one that takes a single series. A chart with no type has none to add.
    pub(crate) fn can_add_series(&self) -> bool {
        match self.chart_type.map(ChartTypeV1::series_limit) {
            None => false,
            Some(SeriesLimitV1::Many) => true,
            Some(SeriesLimitV1::One) => self.series.is_empty(),
        }
    }

    /// Chooses the chart type. A chart that takes one series keeps only the first when the type
    /// changes to one that takes a single series; roles the new type does not use stay on the
    /// series, so changing back loses nothing.
    pub(crate) fn set_chart_type(&mut self, chart_type: Option<ChartTypeV1>) {
        // Between an axis chart and a round one the column that says where each point is changes its
        // role, from the categories to the labels or back; the series keep it.
        if let (Some(from), Some(to)) = (self.chart_type, chart_type)
            && from.family() != to.family()
        {
            let (old, new) = (from.category_role(), to.category_role());
            for series in &mut self.series {
                if let Some(columns) = series.roles.remove(old) {
                    series.roles.entry(new.to_string()).or_insert(columns);
                }
                if series.summary == ChartSummaryV1::AsIs {
                    series.summary = to.default_summary();
                }
            }
        }
        self.chart_type = chart_type;
        if chart_type.map(ChartTypeV1::series_limit) == Some(SeriesLimitV1::One) {
            self.series.truncate(1);
        }
    }

    /// Whether some of the series that are shown use the right axis and some the left, so the chart
    /// has two value axes. With all on one side there is one axis, whichever side that is.
    pub(crate) fn uses_both_y_axes(&self) -> bool {
        // A horizontal bar chart has one value axis, along the bottom, and a waterfall has one too.
        if matches!(self.chart_type, Some(ChartTypeV1::HorizontalBar | ChartTypeV1::Histogram | ChartTypeV1::Heatmap | ChartTypeV1::Radar | ChartTypeV1::Waterfall | ChartTypeV1::Scatter)) {
            return false;
        }
        let shown = || self.series.iter().filter(|series| !series.hidden);
        shown().any(|series| series.y_axis == ChartYAxisV1::Left) && shown().any(|series| series.y_axis == ChartYAxisV1::Right)
    }

    /// Takes the styling off one entry of a series: its colour and how its line is drawn. Its label
    /// and whether it is shown are not styling and stay.
    pub(crate) fn reset_entry_style(&mut self, series_id: &str, key: &str) {
        if let Some(series) = self.series.iter_mut().find(|series| series.id == series_id) {
            series.reset_entry_style(key);
        }
    }

    /// Takes the styling off a series and all of its entries.
    pub(crate) fn reset_series_style(&mut self, series_id: &str) {
        if let Some(series) = self.series.iter_mut().find(|series| series.id == series_id) {
            series.reset_style();
        }
    }

    /// Takes the styling off what all series are drawn with, and off every series and entry.
    pub(crate) fn reset_all_series_style(&mut self) {
        self.series_style.clear();
        self.style.remove(crate::chart_style::ID_SERIES_WIDTH);
        self.series.iter_mut().for_each(ChartSeriesV1::reset_style);
    }

    /// Takes all the styling off the chart: every setting of every part, the background and the border,
    /// and the colours and line settings of every series and entry. What is drawn stays: the type, the
    /// series with their columns, filters and limits, their names, labels and what is hidden.
    pub(crate) fn reset_all_style(&mut self) {
        self.style.clear();
        self.background_color = None;
        self.border = None;
        self.reset_all_series_style();
    }

    /// Returns a series id that no series of the chart has.
    pub(crate) fn next_series_id(&self) -> String {
        (1..)
            .map(|number| format!("series-{number}"))
            .find(|id| self.series.iter().all(|series| &series.id != id))
            .expect("an unused number exists")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn field(name: &str) -> QueryColumnSourceV1 {
        QueryColumnSourceV1::Field { source_id: None, name: name.to_string() }
    }

    const QUERY: &str = "6f9619ff-8b86-d011-b42d-00cf4fc964ff";

    fn series(id: &str) -> ChartSeriesV1 {
        let mut series = ChartSeriesV1 { id: id.to_string(), query_id: QUERY.to_string(), ..Default::default() };
        series.set_column(ROLE_CATEGORIES, Some(field("Month")));
        series.set_column(ROLE_VALUES, Some(field("Sales")));
        series
    }

    #[test]
    fn every_chart_type_is_offered() {
        assert_eq!(ChartTypeV1::all(), [ChartTypeV1::Line, ChartTypeV1::Area, ChartTypeV1::Bar, ChartTypeV1::HorizontalBar, ChartTypeV1::Histogram, ChartTypeV1::Pie, ChartTypeV1::Funnel, ChartTypeV1::Heatmap, ChartTypeV1::Treemap, ChartTypeV1::Radar, ChartTypeV1::Waterfall, ChartTypeV1::Gauge, ChartTypeV1::Scatter]);
    }

    #[test]
    fn changing_between_a_line_and_a_pie_carries_the_column_for_the_categories_or_labels() {
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Line));
        let mut line = series("a");
        line.set_column(ROLE_CATEGORIES, Some(field("Month")));
        line.set_column(ROLE_VALUES, Some(field("Sales")));
        line.set_columns(ROLE_SPLIT_BY, vec![field("Region")]);
        chart.series = vec![line];
        chart.set_chart_type(Some(ChartTypeV1::Pie));
        let ring = &chart.series[0];
        assert_eq!(ring.column(ROLE_LABELS), Some(&field("Month")), "the categories are the labels now");
        assert!(ring.column(ROLE_CATEGORIES).is_none() && ring.column(ROLE_VALUES).is_some());
        assert_eq!(ring.summary, ChartSummaryV1::Sum, "a pie has a slice for each label, so rows are added up");
        assert!(ring.is_complete(ChartTypeV1::Pie));
        // Back again, and a column chosen for the labels is not lost to a categories column that was set.
        chart.set_chart_type(Some(ChartTypeV1::Line));
        assert_eq!(chart.series[0].column(ROLE_CATEGORIES), Some(&field("Month")));
        assert!(chart.series[0].has_entry_rows(ChartTypeV1::Line), "the group column was kept");
        // A pie's series are rings of slices, and a line's make rows only when grouped.
        assert!(chart.series[0].has_entry_rows(ChartTypeV1::Pie));
        let plain = series("b");
        assert!(!plain.has_entry_rows(ChartTypeV1::Line) && plain.has_entry_rows(ChartTypeV1::Pie));
        assert_eq!((ChartTypeV1::Line.series_group_label(), ChartTypeV1::Pie.series_group_label()), ("Series", "Rings"));
    }

    #[test]
    fn a_new_chart_has_no_type_and_no_series_and_writes_nothing() {
        let chart = ChartObjectV1::default();
        assert_eq!(chart.chart_type, None);
        assert!(chart.is_unbound() && !chart.can_add_series());
        assert_eq!(serde_json::to_value(&chart).unwrap(), json!({}));
    }

    #[test]
    fn a_chart_of_a_many_series_type_takes_series_without_limit() {
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Line));
        assert!(chart.can_add_series());
        chart.series = vec![series("a"), series("b"), series("c")];
        assert!(chart.can_add_series());
    }

    #[test]
    fn the_roles_of_the_line_chart_say_what_is_needed() {
        let roles = ChartTypeV1::Line.roles();
        assert_eq!(roles.iter().map(|role| role.id).collect::<Vec<_>>(), ["categories", "values", "split_by"]);
        assert_eq!(roles.iter().map(|role| role.label).collect::<Vec<_>>(), ["X axis", "Y axis", "Group by"]);
        assert!(ChartTypeV1::Line.role(ROLE_VALUES).is_some_and(|role| role.required && role.column == RoleColumnV1::Any));
        assert!(ChartTypeV1::Line.role(ROLE_SPLIT_BY).is_some_and(|role| !role.required));
        assert!(ChartTypeV1::Line.role("nonsense").is_none());
    }

    #[test]
    fn every_chart_type_says_how_many_series_and_which_components_it_has() {
        use ChartComponentV1::*;
        let components = |chart_type: ChartTypeV1| chart_type.components().to_vec();
        assert_eq!(components(ChartTypeV1::Line), [Title, Legend, XAxis, YAxis, Grid, DataLabels]);
        assert_eq!(components(ChartTypeV1::Area), [Title, Legend, XAxis, YAxis, Areas, Grid, DataLabels], "a line chart with its areas");
        assert_eq!(components(ChartTypeV1::Histogram), [Title, Legend, XAxis, YAxis, Bins, Grid], "the axes and the bins it counts into");
        assert_eq!(components(ChartTypeV1::Funnel), [Title, Legend, Funnel, DataLabels], "no axes, and its stages");
        assert_eq!(components(ChartTypeV1::Heatmap), [Title, XAxis, YAxis, Heatmap], "one series needs no legend");
        assert_eq!(components(ChartTypeV1::Treemap), [Title, Legend, Treemap], "no axes, and its tiles");
        assert_eq!(components(ChartTypeV1::Radar), [Title, Legend, YAxis, Radar], "the labels of its rings, and its web");
        assert_eq!(ChartTypeV1::Funnel.series_limit(), SeriesLimitV1::One);
        assert_eq!(components(ChartTypeV1::Pie), [Title, Legend, Pie, DataLabels], "a pie has no axes, and has its circle");
        assert_eq!(components(ChartTypeV1::Waterfall), [Title, XAxis, YAxis, Bars, Grid, DataLabels], "one series needs no legend");
        assert_eq!(components(ChartTypeV1::Scatter), [Title, Legend, XValueAxis, YAxis, Scatter, Grid], "a scale of numbers on each axis");
        assert_eq!(components(ChartTypeV1::Gauge), [Title, Legend, Gauge, DataLabels], "a dial has no axes");
        assert_eq!(ChartTypeV1::Waterfall.series_limit(), SeriesLimitV1::One);
        let described = [ChartTypeV1::Line, ChartTypeV1::Area, ChartTypeV1::Bar, ChartTypeV1::HorizontalBar, ChartTypeV1::Histogram, ChartTypeV1::Pie, ChartTypeV1::Funnel, ChartTypeV1::Heatmap, ChartTypeV1::Treemap, ChartTypeV1::Radar, ChartTypeV1::Waterfall];
        for chart_type in &described {
            if chart_type.series_limit() == SeriesLimitV1::Many {
                assert!(chart_type.components().contains(&Legend), "{chart_type:?} names its several series");
            }
            assert!(chart_type.roles().iter().any(|role| role.id == ROLE_VALUES), "{chart_type:?} draws values");
            assert!(!chart_type.label().is_empty() && !chart_type.series_name().is_empty());
        }
    }

    #[test]
    fn components_are_found_by_the_ids_they_are_selected_under() {
        for chart_type in [ChartTypeV1::Line, ChartTypeV1::Area, ChartTypeV1::Bar, ChartTypeV1::HorizontalBar, ChartTypeV1::Histogram, ChartTypeV1::Pie, ChartTypeV1::Funnel, ChartTypeV1::Heatmap, ChartTypeV1::Treemap, ChartTypeV1::Waterfall] {
            for component in chart_type.components() {
                assert_eq!(ChartComponentV1::from_id(component.id()), Some(*component));
            }
        }
        assert_eq!(ChartComponentV1::from_id("nonsense"), None);
    }

    #[test]
    fn choosing_a_single_series_type_keeps_only_the_first_series() {
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Line));
        chart.series = vec![series("a"), series("b")];
        chart.set_chart_type(Some(ChartTypeV1::Waterfall));
        assert_eq!(chart.series.len(), 1);
        assert!(!chart.can_add_series(), "a single-series chart with its series takes no more");
        chart.series.clear();
        assert!(chart.can_add_series());
    }

    #[test]
    fn a_series_is_complete_with_a_query_and_the_required_roles() {
        let mut one = series("a");
        assert!(one.is_complete(ChartTypeV1::Line));
        one.set_column(ROLE_VALUES, None);
        assert!(!one.is_complete(ChartTypeV1::Line), "the values are required");
        let mut two = series("b");
        two.query_id = "Sales by month".to_string();
        assert!(!two.is_complete(ChartTypeV1::Line), "a query that is not a UUID is no query");
        let mut three = series("c");
        three.set_column(ROLE_SPLIT_BY, None);
        assert!(three.is_complete(ChartTypeV1::Line), "the split is optional");
    }

    #[test]
    fn a_chart_with_series_and_style_round_trips() {
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Line));
        let mut first = series("series-1");
        first.name = "Sales (USD)".to_string();
        first.summary = ChartSummaryV1::Sum;
        first.color = Some("#336699".to_string());
        first.set_column(ROLE_SPLIT_BY, Some(field("Region")));
        chart.series = vec![first, series("series-2")];
        chart.style.insert("series.smooth".to_string(), json!(true));
        let written = serde_json::to_value(&chart).unwrap();
        assert_eq!(written["chart_type"], "line");
        assert_eq!(written["series"][0]["summary"], "sum");
        assert_eq!(written["series"][0]["roles"]["values"][0]["name"], "Sales");
        assert_eq!(serde_json::from_value::<ChartObjectV1>(written).unwrap(), chart);
    }

    #[test]
    fn a_series_writes_only_what_differs_from_the_default() {
        let written = serde_json::to_value(series("a")).unwrap();
        assert!(written.get("name").is_none() && written.get("summary").is_none() && written.get("color").is_none());
        assert_eq!(written["query_id"], QUERY);
    }

    #[test]
    fn the_query_key_is_the_uuid_text_only_when_it_is_one() {
        let mut one = series("a");
        one.query_id = format!(" {} ", QUERY.to_uppercase());
        assert_eq!(one.query_key(), QUERY);
        one.query_id = "Sales by month".to_string();
        assert_eq!(one.query_key(), "");
    }

    #[test]
    fn series_ids_are_unique_even_after_one_is_removed() {
        let mut chart = ChartObjectV1::default();
        assert_eq!(chart.next_series_id(), "series-1");
        chart.series = vec![series("series-1"), series("series-2")];
        assert_eq!(chart.next_series_id(), "series-3");
        chart.series.remove(0);
        assert_eq!(chart.next_series_id(), "series-1");
    }

    #[test]
    fn resetting_style_takes_it_off_an_entry_a_series_or_all_series_and_keeps_names_and_visibility() {
        let styled = |name: &str, hidden: bool| ChartEntryV1 {
            name: name.to_string(),
            hidden,
            color: Some("#112233".to_string()),
            style: [("series.smooth".to_string(), Value::Bool(true))].into(),
        };
        let mut chart = ChartObjectV1::default();
        chart.series_style.insert("series.smooth".to_string(), Value::Bool(true));
        chart.style.insert(crate::chart_style::ID_SERIES_WIDTH.to_string(), Value::from(6.0));
        chart.style.insert("title.size".to_string(), Value::from(30.0));
        for id in ["a", "b"] {
            let mut series = series(id);
            series.color = Some("#445566".to_string());
            series.style.insert("series.fill".to_string(), Value::Bool(true));
            series.entries.insert("North".to_string(), styled("Nord", false));
            series.entries.insert("South".to_string(), styled("", true));
            series.entries.insert("East".to_string(), ChartEntryV1 { color: Some("#000000".to_string()), ..Default::default() });
            chart.series.push(series);
        }
        // One entry: its colour and style go, its label and visibility stay, and an entry left
        // saying nothing is dropped.
        chart.reset_entry_style("a", "North");
        chart.reset_entry_style("a", "East");
        let a = &chart.series[0];
        assert_eq!(a.entries["North"], ChartEntryV1 { name: "Nord".to_string(), ..Default::default() });
        assert!(!a.entries.contains_key("East"));
        assert!(a.style.contains_key("series.fill") && chart.series[1].entries["North"].color.is_some(), "nothing else changed");
        // One series: its style and all its entries'.
        chart.reset_series_style("a");
        let a = &chart.series[0];
        assert!(a.style.is_empty() && a.color.is_none());
        assert_eq!(a.entries.len(), 2, "North keeps its label and South its hidden flag");
        assert!(a.entries.values().all(|entry| entry.color.is_none() && entry.style.is_empty()));
        assert!(a.entries["South"].hidden);
        assert!(!chart.series[1].style.is_empty(), "the other series is as it was");
        // All series.
        chart.reset_all_series_style();
        assert!(!chart.style.contains_key(crate::chart_style::ID_SERIES_WIDTH) && chart.style.contains_key("title.size"), "the line width goes and the rest of the chart's style stays");
        assert!(chart.series_style.is_empty() && chart.series.iter().all(|series| series.style.is_empty() && series.color.is_none()));
        assert!(chart.series[1].entries.values().all(|entry| entry.color.is_none() && entry.style.is_empty()));
    }

    #[test]
    fn resetting_the_whole_chart_takes_off_all_style_and_keeps_what_is_drawn() {
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Line));
        chart.style.insert("grid.width".to_string(), Value::from(3.0));
        chart.style.insert("series.line_width".to_string(), Value::from(6.0));
        chart.series_style.insert("series.smooth".to_string(), Value::Bool(true));
        chart.background_color = Some("#101010".to_string());
        chart.border = Some(crate::state::StrokeV1 { color: "#ff0000".to_string(), width: crate::state::LengthV1::points(2.0), ..Default::default() });
        let mut line = series("a");
        line.name = "Sales".to_string();
        line.entry_limit = 3;
        line.hidden = true;
        line.color = Some("#445566".to_string());
        line.style.insert("series.fill".to_string(), Value::Bool(true));
        line.entries.insert("North".to_string(), ChartEntryV1 { name: "Nord".to_string(), color: Some("#112233".to_string()), ..Default::default() });
        chart.series = vec![line];
        chart.reset_all_style();
        assert!(chart.style.is_empty() && chart.series_style.is_empty() && chart.background_color.is_none() && chart.border.is_none());
        let kept = &chart.series[0];
        assert!(kept.style.is_empty() && kept.color.is_none() && kept.entries["North"].color.is_none());
        assert_eq!((kept.name.as_str(), kept.entry_limit, kept.hidden, kept.entries["North"].name.as_str()), ("Sales", 3, true, "Nord"));
        assert_eq!(chart.chart_type, Some(ChartTypeV1::Line));
        // A chart with nothing set has nothing to reset.
        let mut again = chart.clone();
        again.reset_all_style();
        assert_eq!(again, chart);
    }

    #[test]
    fn a_filter_keeps_or_drops_the_values_it_lists() {
        let only = ChartFilterV1 { column: field("Region"), mode: FilterModeV1::Only, values: vec!["North".into(), BLANK_VALUE.into()], rules: None };
        assert!(only.passes(Some("North")) && only.passes(None) && !only.passes(Some("South")) && !only.passes(Some("north")));
        let except = ChartFilterV1 { column: field("Region"), mode: FilterModeV1::Except, values: vec!["South".into()], rules: None };
        assert!(except.passes(Some("North")) && except.passes(Some("East")) && !except.passes(Some("South")), "a new value is let through");
        assert!(ChartFilterV1 { column: field("Region"), mode: FilterModeV1::Except, values: vec![], rules: None }.is_open());
        assert!(!only.is_open() && !except.is_open());
    }

    #[test]
    fn a_series_with_filters_round_trips_and_writes_none_when_it_has_none() {
        let mut one = series("a");
        assert!(serde_json::to_value(&one).unwrap().get("filters").is_none());
        one.filters = vec![ChartFilterV1 { column: field("Region"), mode: FilterModeV1::Except, values: vec!["South".into()], rules: None }];
        let written = serde_json::to_value(&one).unwrap();
        assert_eq!(written["filters"][0]["mode"], "except");
        assert_eq!(serde_json::from_value::<ChartSeriesV1>(written).unwrap(), one);
    }

    #[test]
    fn a_text_style_is_saved_only_while_it_is_set() {
        let mut chart = ChartObjectV1::default();
        assert_eq!(chart.style_text(STYLE_Y_PREFIX), "");
        chart.set_style_text(STYLE_Y_PREFIX, "$");
        chart.set_style_text(STYLE_Y_SUFFIX, " k");
        assert_eq!((chart.style_text(STYLE_Y_PREFIX).as_str(), chart.style_text(STYLE_Y_SUFFIX).as_str()), ("$", " k"));
        assert_eq!(serde_json::to_value(&chart).unwrap()["style"]["y_axis.prefix"], "$");
        chart.set_style_text(STYLE_Y_PREFIX, "");
        assert!(!chart.style.contains_key(STYLE_Y_PREFIX) && chart.style.contains_key(STYLE_Y_SUFFIX));
    }

    #[test]
    fn a_role_can_take_several_columns_in_order() {
        let mut one = series("a");
        one.set_columns(ROLE_SPLIT_BY, vec![field("Division"), field("Site")]);
        assert_eq!(one.columns(ROLE_SPLIT_BY), [field("Division"), field("Site")]);
        assert_eq!(one.column(ROLE_SPLIT_BY), Some(&field("Division")));
        one.set_columns(ROLE_SPLIT_BY, vec![]);
        assert!(one.columns(ROLE_SPLIT_BY).is_empty() && !one.roles.contains_key(ROLE_SPLIT_BY));
        assert!(ChartTypeV1::Line.role(ROLE_SPLIT_BY).is_some_and(|role| role.multiple && role.label == "Group by"));
        assert!(ChartTypeV1::Line.role(ROLE_VALUES).is_some_and(|role| !role.multiple));
    }

    #[test]
    fn changing_back_keeps_the_roles_a_type_does_not_use() {
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Line));
        let mut first = series("series-1");
        first.set_column("size", Some(field("Weight")));
        chart.series = vec![first.clone()];
        chart.set_chart_type(None);
        chart.set_chart_type(Some(ChartTypeV1::Line));
        assert_eq!(chart.series, vec![first], "nothing is lost by choosing a type again");
    }
}
