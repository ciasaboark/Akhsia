//! What a heatmap draws from its series.
//!
//! A heatmap is one series: a grid with a column for each value of the columns role and a row for each value of
//! the rows role, and in each cell the values of the rows of the result that belong to it, combined by the
//! series' summary (added up unless it says otherwise). A cell no row belongs to is left empty. The columns and the
//! rows are in the order their values first appear in the result, the first row at the top, so a query's ORDER BY
//! decides them.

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
    let mut lines = expand_series(result, columns, values, &[rows], &filters, summary);
    if lines.is_empty() {
        return None;
    }
    // The series sorts its groups; a grid reads in the order the query gave, which is how a weekday or a region is put in order.
    let first_seen = |group: &str| result.rows.iter().position(|row| row.values.get(rows).and_then(|cell| cell.text.as_deref()).unwrap_or(crate::state::BLANK_VALUE) == group).unwrap_or(usize::MAX);
    lines.sort_by_key(|line| first_seen(&line.group));
    // The chart draws its first row at the bottom, and a grid starts at the top.
    lines.reverse();
    // The columns are in the order their values first appear in the result, like the rows.
    let present: std::collections::HashSet<&str> = lines.iter().flat_map(|line| line.points.iter().map(|point| point.category.as_str())).collect();
    let mut x_keys: Vec<String> = Vec::new();
    for row in &result.rows {
        let key = row.values.get(columns).and_then(|cell| cell.text.as_deref()).unwrap_or(crate::state::BLANK_VALUE);
        if present.contains(key) && !x_keys.iter().any(|known| known == key) {
            x_keys.push(key.to_string());
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ChartObjectV1, ChartTypeV1, ChartSeriesV1, QueryColumnSourceV1, ResultCell, ResultColumn, ResultRow};

    #[test]
    fn rows_come_in_the_order_the_query_gave_them_with_the_first_at_the_top() {
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let query = "6f9619ff-8b86-d011-b42d-00cf4fc964ff";
        let mut series = ChartSeriesV1 { id: "s".into(), query_id: query.into(), ..Default::default() };
        series.set_column(ROLE_CATEGORIES, Some(field("hour")));
        series.set_column(ROLE_ROWS, Some(field("day")));
        series.set_column(ROLE_VALUES, Some(field("n")));
        let chart = ChartObjectV1 { chart_type: Some(ChartTypeV1::Heatmap), series: vec![series], ..Default::default() };
        let rows = ["Mon", "Tue", "Wed", "Mon", "Tue", "Wed"].iter().zip(["1", "1", "1", "2", "2", "2"]).enumerate().map(|(n, (day, hour))| ResultRow {
            values: vec![ResultCell::value(day.to_string()), ResultCell::value(hour.to_string()), ResultCell::value((n + 1).to_string())],
        });
        let result = QueryResult {
            columns: ["day", "hour", "n"].iter().map(|name| ResultColumn::new(name.to_string(), None)).collect(),
            rows: rows.collect(),
            row_count: 6,
        };
        let lookup = |_: &str| Some(&result);
        let (ChartInput::Heatmap(input), _) = heatmap_input_with_entries(&chart, &lookup).unwrap() else { panic!("a heatmap") };
        // Drawn from the bottom up, so the last row of the data is first.
        assert_eq!(input.y_labels, ["Wed", "Tue", "Mon"]);
        assert_eq!(input.x_labels, ["1", "2"]);
    }
}
