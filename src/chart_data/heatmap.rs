//! What a heatmap draws from its series.
//!
//! A heatmap is one series: a grid with a column for each value of the columns role and a row for each value of
//! the rows role, and in each cell the values of the rows of the result that belong to it, combined by the
//! series' summary (added up unless it says otherwise). A cell no row belongs to is left empty. The columns and
//! the rows are in the order their values first appear.

use crate::chart_render::{ChartInput, HeatmapChartInput};
use crate::state::{ChartSummaryV1, QueryResult, ROLE_CATEGORIES, ROLE_ROWS, ROLE_VALUES};

use super::{column_formatter, column_index, expand_series, resolve_filters};

/// Builds what a heatmap draws from a chart's series. The chart has one series; one that cannot be drawn makes `None`.
pub(crate) fn heatmap_input_with_entries<'a>(
    chart: &crate::state::ChartObjectV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> Option<(ChartInput, Vec<(String, String)>)> {
    let chart_type = chart.chart_type?;
    let series = chart.series.iter().find(|series| !series.hidden && series.is_complete(chart_type))?;
    let result = result_of(&series.query_key())?;
    let lookup = |role: &str| series.column(role).and_then(|source| column_index(result, source));
    let (columns, rows, values) = (lookup(ROLE_CATEGORIES)?, lookup(ROLE_ROWS)?, lookup(ROLE_VALUES)?);
    let filters = resolve_filters(result, &series.filters);
    // Rows that share a cell are one value, so a series that keeps every row is added up.
    let summary = if series.summary == ChartSummaryV1::AsIs { ChartSummaryV1::Sum } else { series.summary };
    // One line for each value of the rows column, with a point for each column value it has.
    let lines = expand_series(result, columns, values, &[rows], &filters, summary);
    if lines.is_empty() {
        return None;
    }
    let mut x_keys: Vec<String> = Vec::new();
    for line in &lines {
        for point in &line.points {
            if !x_keys.contains(&point.category) {
                x_keys.push(point.category.clone());
            }
        }
    }
    let formatter = column_formatter(result, columns, series.formats.get(ROLE_CATEGORIES));
    let mut cells = Vec::new();
    for (y, line) in lines.iter().enumerate() {
        for point in &line.points {
            if let (Some(value), Some(x)) = (point.value, x_keys.iter().position(|key| *key == point.category)) {
                cells.push((y * x_keys.len() + x, value));
            }
        }
    }
    if cells.is_empty() {
        return None;
    }
    let input = HeatmapChartInput {
        x_labels: x_keys.iter().map(|key| formatter.text(Some(key)).into_owned()).collect(),
        y_labels: lines.iter().map(|line| line.group.clone()).collect(),
        cells,
        title: String::new(),
        style: crate::chart_style::apply(chart_type, &chart.style),
        background: chart.background_color.clone(),
        ..Default::default()
    };
    Some((ChartInput::Heatmap(input), Vec::new()))
}
