//! What a waterfall chart draws from its series.
//!
//! A waterfall is one series. Each row is a step: its value is added to the running sum, and the bar
//! runs from where the sum was to where it is now. A row the total column marks as a total is a bar
//! from nothing to the running sum, which the library works out, so its own value is not used.

use crate::chart_render::{AxisChartInput, AxisKind, ChartInput, ChartSeries};
use crate::state::{ChartSeriesV1, ChartSummaryV1, QueryResult, ROLE_CATEGORIES, ROLE_TOTAL, ROLE_VALUES};

use super::{ResolvedFilter, column_index, expand_series, resolve_filters, row_passes};

/// One bar of a waterfall.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Step {
    /// The label under the bar.
    pub(crate) category: String,
    /// How much it adds to the sum, or takes away; not used by a total.
    pub(crate) value: f64,
    /// Whether the bar shows the running sum.
    pub(crate) total: bool,
}

/// Whether a cell of the total column marks a bar as a total: yes, true, 1, or the word total.
pub(crate) fn marks_a_total(text: Option<&str>) -> bool {
    text.is_some_and(|text| {
        crate::formatting::infer::parse_boolean(text) == Some(true) || text.trim().eq_ignore_ascii_case("total")
    })
}

/// Reads the steps a series makes from a result, in the order of its rows. With a way to combine rows,
/// rows of the same category are one step, in the order the categories first appear, and a step is a
/// total when any of its rows is. A row with no value is left out unless it is a total, which has none
/// of its own.
pub(crate) fn steps_of(series: &ChartSeriesV1, result: &QueryResult, filters: &[ResolvedFilter<'_>]) -> Vec<Step> {
    let lookup = |role: &str| series.column(role).and_then(|source| column_index(result, source));
    let (Some(categories), Some(values)) = (lookup(ROLE_CATEGORIES), lookup(ROLE_VALUES)) else {
        return Vec::new();
    };
    let totals = lookup(ROLE_TOTAL);
    // Which of the rows that are drawn are totals, in the order they come.
    let flags: Vec<(String, bool)> = result
        .rows
        .iter()
        .filter(|row| row_passes(row, filters))
        .filter_map(|row| {
            let category = row.values.get(categories).and_then(|cell| cell.text.clone())?;
            let total = totals.is_some_and(|index| marks_a_total(row.values.get(index).and_then(|cell| cell.text.as_deref())));
            Some((category, total))
        })
        .collect();
    let points: Vec<_> = expand_series(result, categories, values, &[], filters, series.summary).into_iter().flat_map(|line| line.points).collect();
    points
        .into_iter()
        .enumerate()
        .filter_map(|(index, point)| {
            let total = if series.summary == ChartSummaryV1::AsIs {
                flags.get(index).is_some_and(|(_, total)| *total)
            } else {
                flags.iter().any(|(category, total)| *total && *category == point.category)
            };
            match (point.value, total) {
                (Some(value), _) => Some(Step { category: point.category, value, total }),
                (None, true) => Some(Step { category: point.category, value: 0.0, total }),
                (None, false) => None,
            }
        })
        .collect()
}

/// Builds what a waterfall draws from a chart's series. The chart has one series; one that cannot be
/// drawn makes `None`.
pub(crate) fn waterfall_input_with_entries<'a>(
    chart: &crate::state::ChartObjectV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> Option<(ChartInput, Vec<(String, String)>)> {
    let chart_type = chart.chart_type?;
    let series = chart.series.iter().find(|series| !series.hidden && series.is_complete(chart_type))?;
    let result = result_of(&series.query_key())?;
    let steps = steps_of(series, result, &resolve_filters(result, &series.filters));
    if steps.is_empty() {
        return None;
    }
    let categories_column = series.column(ROLE_CATEGORIES).and_then(|source| column_index(result, source))?;
    let formatter = super::column_formatter(result, categories_column, series.formats.get(ROLE_CATEGORIES));
    let input = AxisChartInput {
        kind: AxisKind::Waterfall,
        categories: steps.iter().map(|step| formatter.text(Some(&step.category)).into_owned()).collect(),
        series: vec![ChartSeries {
            name: super::series_title(series),
            values: steps.iter().map(|step| Some(if step.total { 0.0 } else { step.value })).collect(),
            color: None,
            style: Default::default(),
            y_axis_index: 0,
        }],
        totals: steps.iter().map(|step| step.total).collect(),
        title: String::new(),
        x_prefix: chart.style_text(crate::state::STYLE_X_PREFIX),
        x_suffix: chart.style_text(crate::state::STYLE_X_SUFFIX),
        y_prefix: chart.style_text(crate::state::STYLE_Y_PREFIX),
        y_suffix: chart.style_text(crate::state::STYLE_Y_SUFFIX),
        style: crate::chart_style::apply(chart_type, &chart.style),
        background: chart.background_color.clone(),
        ..Default::default()
    };
    Some((ChartInput::Axis(input), Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formatting::DataKind;
    use crate::state::{ChartObjectV1, ChartTypeV1, QueryColumnSourceV1, ResultCell, ResultColumn, ResultRow};

    const QUERY: &str = "6f9619ff-8b86-d011-b42d-00cf4fc964ff";

    fn result(rows: &[[&str; 3]]) -> QueryResult {
        let column = |name: &str, kind| ResultColumn { name: name.to_string(), source: None, kind };
        QueryResult {
            columns: vec![column("Step", DataKind::Text), column("Change", DataKind::Number), column("Total", DataKind::Text)],
            rows: rows
                .iter()
                .map(|row| ResultRow { values: row.iter().map(|text| if text.is_empty() { ResultCell::null() } else { ResultCell::value(text.to_string()) }).collect() })
                .collect(),
            row_count: rows.len(),
        }
    }

    fn series(with_totals: bool) -> ChartSeriesV1 {
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut series = ChartSeriesV1 { id: "s".to_string(), query_id: QUERY.to_string(), ..Default::default() };
        series.set_column(ROLE_CATEGORIES, Some(field("Step")));
        series.set_column(ROLE_VALUES, Some(field("Change")));
        if with_totals {
            series.set_column(ROLE_TOTAL, Some(field("Total")));
        }
        series
    }

    #[test]
    fn a_row_is_a_total_when_its_column_says_yes_true_1_or_total() {
        for yes in ["yes", "Yes", "TRUE", "t", "y", "1", "total", " Total "] {
            assert!(marks_a_total(Some(yes)), "{yes}");
        }
        for no in ["no", "false", "0", "", "sum", "totals"] {
            assert!(!marks_a_total(Some(no)), "{no}");
        }
        assert!(!marks_a_total(None), "a blank cell is not a total");
    }

    #[test]
    fn each_row_is_a_step_and_a_total_is_marked_by_its_column_and_has_no_value_of_its_own() {
        let data = result(&[["Start", "100", "no"], ["Sales", "60", ""], ["Costs", "-45", "false"], ["Odd", "", "no"], ["Profit", "999", "yes"], ["Closing", "", "total"]]);
        let steps = steps_of(&series(true), &data, &[]);
        let summary: Vec<(&str, f64, bool)> = steps.iter().map(|step| (step.category.as_str(), step.value, step.total)).collect();
        // The row with no value is left out; a total with none is still a bar.
        assert_eq!(summary, [("Start", 100.0, false), ("Sales", 60.0, false), ("Costs", -45.0, false), ("Profit", 999.0, true), ("Closing", 0.0, true)]);
        // Without the column nothing is a total.
        assert!(steps_of(&series(false), &data, &[]).iter().all(|step| !step.total));
    }

    #[test]
    fn with_a_way_to_combine_rows_the_rows_of_a_category_are_one_step_and_a_total_if_any_is() {
        let data = result(&[["Sales", "10", "no"], ["Costs", "-4", "no"], ["Sales", "5", "no"], ["Costs", "-1", "yes"]]);
        let mut grouped = series(true);
        grouped.summary = ChartSummaryV1::Sum;
        let steps = steps_of(&grouped, &data, &[]);
        assert_eq!(steps, [Step { category: "Sales".into(), value: 15.0, total: false }, Step { category: "Costs".into(), value: -5.0, total: true }]);
        // Counting works on any column.
        grouped.summary = ChartSummaryV1::Count;
        assert_eq!(steps_of(&grouped, &data, &[]).iter().map(|step| step.value).collect::<Vec<_>>(), [2.0, 2.0]);
    }

    #[test]
    fn a_chart_of_a_waterfall_series_is_a_waterfall_with_its_totals_beside_its_values() {
        let data = result(&[["Start", "100", ""], ["Costs", "-30", "no"], ["End", "70", "yes"]]);
        let lookup = |key: &str| (key == QUERY).then_some(&data);
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Waterfall));
        chart.series = vec![series(true)];
        let (input, entries) = waterfall_input_with_entries(&chart, &lookup).unwrap();
        let ChartInput::Axis(input) = input else { panic!("a waterfall is drawn on axes") };
        assert_eq!(input.kind, AxisKind::Waterfall);
        assert_eq!(input.categories, ["Start", "Costs", "End"]);
        assert_eq!(input.series[0].values, [Some(100.0), Some(-30.0), Some(0.0)], "a total's value is the library's to work out");
        assert_eq!(input.totals, [false, false, true]);
        assert!(entries.is_empty(), "the library has no colour for one bar, so a bar is not an entry");
        // Hidden or without a query result, there is nothing to draw.
        chart.series[0].hidden = true;
        assert!(waterfall_input_with_entries(&chart, &lookup).is_none());
        chart.series[0].hidden = false;
        assert!(waterfall_input_with_entries(&chart, &|_| None).is_none());
        // The chart goes through the same door as the others.
        assert!(super::super::chart_input(&chart, &lookup).is_some());
    }
}
