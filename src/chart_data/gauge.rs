//! What a gauge draws from its series.
//!
//! A series of a gauge is one number on the dial: the values of its rows, combined by the way the
//! series says (added up unless it says otherwise). With several series the dial has several
//! pointers, or a ring for each.

use serde_json::Value;

use crate::chart_render::{ChartInput, DialValue, GaugeChartInput};
use crate::state::{ChartSeriesV1, ChartSummaryV1, QueryResult, ROLE_VALUES};

use super::{ColorPool, column_index, combine, resolve_filters, row_passes};

/// Returns the number a series puts on the dial: its rows' values combined. Rows that do not pass
/// its filters are left out, and so are values that are not numbers, except when counting. `None`
/// when there is no number to show, such as the average of nothing. Keeping every row, which
/// cannot be one number, is adding them up.
pub(crate) fn value_of(series: &ChartSeriesV1, result: &QueryResult) -> Option<f64> {
    let column = series.column(ROLE_VALUES).and_then(|source| column_index(result, source))?;
    let filters = resolve_filters(result, &series.filters);
    let mut numbers = Vec::new();
    let mut rows = 0;
    for row in result.rows.iter().filter(|row| row_passes(row, &filters)) {
        rows += 1;
        if let Some(number) = row
            .values
            .get(column)
            .and_then(|cell| cell.text.as_deref())
            .and_then(|text| text.trim().parse::<f64>().ok())
            .filter(|number| number.is_finite())
        {
            numbers.push(number);
        }
    }
    let summary = if series.summary == ChartSummaryV1::AsIs { ChartSummaryV1::Sum } else { series.summary };
    combine(summary, &numbers, rows)
}

/// Builds what a gauge draws from a chart's series, with the series id and entry key of each value (the
/// key is empty: a series is one value). A series that cannot be drawn adds nothing, and `None` is
/// returned when nothing is left.
pub(crate) fn gauge_input_with_entries<'a>(
    chart: &crate::state::ChartObjectV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> Option<(ChartInput, Vec<(String, String)>)> {
    let chart_type = chart.chart_type?;
    let mut drawn: Vec<(&ChartSeriesV1, f64)> = Vec::new();
    for series in &chart.series {
        if series.hidden || !series.is_complete(chart_type) {
            continue;
        }
        let Some(result) = result_of(&series.query_key()) else { continue };
        if let Some(value) = value_of(series, result) {
            drawn.push((series, value));
        }
    }
    if drawn.is_empty() {
        return None;
    }
    // A pointer is the colour of its series: its own, or the first of the palette that is free.
    let mut colors = ColorPool::new(chart.series.iter().filter_map(|series| series.entries.get("").and_then(|entry| entry.color.clone())));
    let mut dials = Vec::new();
    let mut entries = Vec::new();
    for (series, value) in drawn {
        let color = match series.entries.get("").and_then(|entry| entry.color.clone()) {
            Some(color) => color,
            None => colors.spare(),
        };
        dials.push(DialValue { name: super::series_title(series), value, color: Some(color) });
        entries.push((series.id.clone(), String::new()));
    }
    let mut style = crate::chart_style::apply(chart_type, &chart.style);
    // The segment below the first threshold is the colour of the first pointer unless the user chose one, so that
    // adding a threshold changes nothing below it.
    let saved = chart.style.get(crate::chart_style::ID_SEGMENTS).map(crate::chart_style::read_segments).unwrap_or_default();
    let segments = crate::chart_style::drawn_segments(&saved, crate::chart_style::theme_of(&chart.style));
    let (low, high) = crate::chart_style::gauge_scale(&chart.style);
    // Only when the first segment is the one drawn first: if the scale starts inside a later one, that one has its own colour.
    let base_is_drawn_first = crate::chart_style::visible_segments(&segments, low, high).start == 0;
    let base_chosen = saved.first().is_some_and(|first| first.color.is_some());
    if base_is_drawn_first && !base_chosen
        && let (Some(first), Some(Value::Array(colors))) = (dials.first().and_then(|dial| dial.color.clone()), style.specific.get_mut("colors"))
        && let Some(base) = colors.first_mut()
    {
        *base = Value::from(first);
    }
    let input = GaugeChartInput { dials, title: String::new(), style, background: chart.background_color.clone() };
    Some((ChartInput::Gauge(input), entries))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use crate::formatting::DataKind;
    use crate::state::{ChartEntryV1, ChartObjectV1, ChartTypeV1, QueryColumnSourceV1, ResultCell, ResultColumn, ResultRow};

    const QUERY: &str = "6f9619ff-8b86-d011-b42d-00cf4fc964ff";

    fn result(values: &[&str]) -> QueryResult {
        QueryResult {
            columns: vec![ResultColumn { name: "Load".to_string(), source: None, kind: DataKind::Number }],
            rows: values.iter().map(|text| ResultRow { values: vec![ResultCell::value(text.to_string())] }).collect(),
            row_count: values.len(),
        }
    }

    fn dial(summary: ChartSummaryV1) -> ChartSeriesV1 {
        let mut series = ChartSeriesV1 { id: "a".to_string(), query_id: QUERY.to_string(), summary, ..Default::default() };
        series.set_column(ROLE_VALUES, Some(QueryColumnSourceV1::Field { source_id: None, name: "Load".to_string() }));
        series
    }

    #[test]
    fn the_rows_of_a_series_are_one_number_by_the_way_they_are_combined() {
        let data = result(&["10", "20", "x", "40"]);
        let value = |summary| value_of(&dial(summary), &data);
        assert_eq!(value(ChartSummaryV1::Sum), Some(70.0));
        assert_eq!(value(ChartSummaryV1::AsIs), Some(70.0), "keeping every row is adding them up, since a dial has one number");
        assert_eq!(value(ChartSummaryV1::Average), Some(70.0 / 3.0), "what is not a number is left out");
        assert_eq!((value(ChartSummaryV1::Min), value(ChartSummaryV1::Max)), (Some(10.0), Some(40.0)));
        assert_eq!(value(ChartSummaryV1::Count), Some(4.0), "every row is counted");
        assert_eq!(value_of(&dial(ChartSummaryV1::Average), &result(&["x"])), None, "no number to show");
    }

    #[test]
    fn a_gauge_has_a_pointer_for_each_series_with_its_colour() {
        let (first, second) = (result(&["30"]), result(&["80", "10"]));
        let lookup = |key: &str| match key {
            QUERY => Some(&first),
            "22222222-2222-2222-2222-222222222222" => Some(&second),
            _ => None,
        };
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Gauge));
        let mut other = dial(ChartSummaryV1::Sum);
        other.id = "b".to_string();
        other.query_id = "22222222-2222-2222-2222-222222222222".to_string();
        other.name = "Memory".to_string();
        chart.series = vec![dial(ChartSummaryV1::Sum), other];
        chart.series[1].entries.insert(String::new(), ChartEntryV1 { color: Some("#112233".to_string()), ..Default::default() });
        let (input, entries) = gauge_input_with_entries(&chart, &lookup).unwrap();
        let ChartInput::Gauge(input) = input else { panic!("a gauge") };
        let seen: Vec<(&str, f64)> = input.dials.iter().map(|dial| (dial.name.as_str(), dial.value)).collect();
        assert_eq!(seen, [("Load", 30.0), ("Memory", 90.0)]);
        assert_eq!(input.dials[1].color.as_deref(), Some("#112233"));
        assert_ne!(input.dials[0].color, input.dials[1].color);
        assert_eq!(entries, [("a".to_string(), String::new()), ("b".to_string(), String::new())]);
        // A hidden series is left off; with nothing left there is nothing to draw.
        chart.series[1].hidden = true;
        let ChartInput::Gauge(one) = gauge_input_with_entries(&chart, &lookup).unwrap().0 else { panic!() };
        assert_eq!(one.dials.len(), 1);
        chart.series[0].hidden = true;
        assert!(gauge_input_with_entries(&chart, &lookup).is_none());
    }

    #[test]
    fn the_segment_below_the_first_threshold_has_the_colour_of_the_first_pointer_until_one_is_chosen() {
        let data = result(&["30"]);
        let lookup = |key: &str| (key == QUERY).then_some(&data);
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Gauge));
        chart.series = vec![dial(ChartSummaryV1::Sum)];
        chart.series[0].entries.insert(String::new(), ChartEntryV1 { color: Some("#112233".to_string()), ..Default::default() });
        let colors = |chart: &ChartObjectV1| {
            let ChartInput::Gauge(input) = gauge_input_with_entries(chart, &lookup).unwrap().0 else { panic!("a gauge") };
            input.style.specific
        };
        assert!(colors(&chart).get("colors").is_none(), "no threshold, no segments");
        chart.style.insert(crate::chart_style::ID_SEGMENTS.to_string(), json!([{}, {"at": 40}, {"at": 70, "color": "#aabbcc"}]));
        let drawn = colors(&chart);
        assert_eq!(drawn["thresholds"], json!([40.0, 70.0]));
        let segments = drawn["colors"].as_array().unwrap();
        assert_eq!((&segments[0], &segments[2]), (&json!("#112233"), &json!("#aabbcc")));
        chart.style.insert(crate::chart_style::ID_SEGMENTS.to_string(), json!([{"color": "#445566"}, {"at": 40}]));
        assert_eq!(colors(&chart)["colors"][0], json!("#445566"), "a colour that was chosen is kept");
        // When the scale begins inside a later segment, that segment's colour is the first drawn, not the pointer's.
        chart.style.insert(crate::chart_style::ID_SEGMENTS.to_string(), json!([{}, {"at": 0.1, "color": "#778899"}, {"at": 0.3}]));
        chart.style.insert("gauge.min".to_string(), json!(0.2));
        chart.style.insert("gauge.max".to_string(), json!(0.4));
        let drawn = colors(&chart);
        assert_eq!(drawn["thresholds"], json!([0.3]));
        assert_eq!(drawn["colors"][0], json!("#778899"));
    }
}
