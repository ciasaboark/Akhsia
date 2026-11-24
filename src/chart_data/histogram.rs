//! What a histogram draws from its series.
//!
//! A series is one column of numbers, and every row is one value of the sample: the library counts them into
//! bins itself. With a group column there is a sample, and so a histogram over the others, for each different
//! value of it. The series and entries of a histogram are coloured and named like the lines of a line chart.

use crate::chart_render::{AxisChartInput, AxisKind, ChartInput, ChartSeries};
use crate::state::{ChartSummaryV1, QueryResult, ROLE_SPLIT_BY, ROLE_VALUES};

use super::{ColorPool, column_index, expand_series, limit_lines, line_name, resolve_filters};

/// Builds what a histogram draws from a chart's series, with the series id and entry key of each sample, in
/// order. `None` when no series can be drawn.
pub(crate) fn histogram_input_with_entries<'a>(
    chart: &crate::state::ChartObjectV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> Option<(ChartInput, Vec<(String, String)>)> {
    let chart_type = chart.chart_type?;
    let mut drawn = Vec::new();
    for series in &chart.series {
        if series.hidden || !series.is_complete(chart_type) {
            continue;
        }
        let Some(result) = result_of(&series.query_key()) else { continue };
        let Some(values) = series.column(ROLE_VALUES).and_then(|source| column_index(result, source)) else { continue };
        let groups: Vec<usize> = series.columns(ROLE_SPLIT_BY).iter().filter_map(|source| column_index(result, source)).collect();
        let filters = resolve_filters(result, &series.filters);
        // The column is both what is at each point and what is counted: every row stays, however often it repeats.
        let lines = limit_lines(expand_series(result, values, values, &groups, &filters, ChartSummaryV1::AsIs), series.entry_limit, series.rank_by);
        if !lines.is_empty() {
            drawn.push((series, lines));
        }
    }
    if drawn.is_empty() {
        return None;
    }
    let several = drawn.len() > 1;
    let mut colors = ColorPool::new(drawn.iter().flat_map(|(series, _)| series.color.iter().cloned().chain(series.entries.values().filter_map(|entry| entry.color.clone()))));
    let mut samples = Vec::new();
    let mut entries = Vec::new();
    for (series, lines) in &drawn {
        for (position, line) in lines.iter().enumerate() {
            let entry = series.entries.get(&line.group);
            let color = match (entry.and_then(|entry| entry.color.as_ref()), position, &series.color) {
                (Some(color), _, _) => color.clone(),
                (None, 0, Some(color)) => color.clone(),
                _ => colors.spare(),
            };
            // The colour is settled even for a hidden entry, so hiding one moves no other.
            if entry.is_some_and(|entry| entry.hidden) {
                continue;
            }
            entries.push((series.id.clone(), line.group.clone()));
            let name = match entry.map(|entry| entry.name.trim()).filter(|name| !name.is_empty()) {
                Some(name) => name.to_string(),
                None => line_name(series, &line.group, several),
            };
            samples.push(ChartSeries { name, values: line.points.iter().map(|point| point.value).collect(), color: Some(color), style: Default::default(), y_axis_index: 0 });
        }
    }
    if samples.is_empty() {
        return None;
    }
    let input = AxisChartInput {
        kind: AxisKind::Histogram,
        stacking: super::stacking_of(chart),
        series: samples,
        x_prefix: chart.style_text(crate::state::STYLE_X_PREFIX),
        x_suffix: chart.style_text(crate::state::STYLE_X_SUFFIX),
        y_prefix: chart.style_text(crate::state::STYLE_Y_PREFIX),
        y_suffix: chart.style_text(crate::state::STYLE_Y_SUFFIX),
        style: crate::chart_style::apply(chart_type, &chart.style),
        background: chart.background_color.clone(),
        ..Default::default()
    };
    Some((ChartInput::Axis(input), entries))
}
