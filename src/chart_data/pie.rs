//! What a pie chart draws from its series.
//!
//! A series of a pie is a ring, and it makes one slice for each value of its labels column: the
//! values of the rows with that label, combined by the series' summary. The slices of a ring are
//! put in the order the series says, and only the best ones are kept when it has a limit.

use crate::chart_render::{ChartInput, PieChartInput, PieSlice};
use crate::formatting::DataKind;
use crate::state::{ChartSeriesV1, ChartSliceOrderV1, ChartSummaryV1, QueryResult, ROLE_LABELS, ROLE_VALUES};

use super::{ColorPool, ResolvedFilter, column_index, compare_categories, expand_series, resolve_filters};

/// One slice of a ring.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Slice {
    /// The label value the slice is for.
    pub(crate) key: String,
    /// How much of the ring it is: more than nothing.
    pub(crate) value: f64,
}

/// Reads the slices a series makes from a result: one for each label, in the order the labels first
/// appear. Rows with no value, or a value that is not more than nothing, make no slice, since a slice
/// of no size has nothing to show and a negative one cannot be drawn. A series that cannot be read
/// from the result makes none. Also returns the kind of the labels column.
pub(crate) fn slices_in_data(series: &ChartSeriesV1, result: &QueryResult, filters: &[ResolvedFilter<'_>]) -> (Vec<Slice>, DataKind) {
    let lookup = |role: &str| series.column(role).and_then(|source| column_index(result, source));
    let (Some(labels), Some(values)) = (lookup(ROLE_LABELS), lookup(ROLE_VALUES)) else {
        return (Vec::new(), DataKind::Unknown);
    };
    // Rows that share a label are one slice, so a series that keeps every row is added up.
    let summary = if series.summary == ChartSummaryV1::AsIs { ChartSummaryV1::Sum } else { series.summary };
    let lines = expand_series(result, labels, values, &[], filters, summary);
    let slices = lines
        .into_iter()
        .flat_map(|line| line.points)
        .filter_map(|point| point.value.filter(|value| *value > 0.0).map(|value| Slice { key: point.category, value }))
        .collect();
    (slices, result.columns.get(labels).map_or(DataKind::Unknown, |column| column.kind))
}

/// Keeps the biggest `limit` of some slices, and puts them in the order asked for. A limit of zero
/// keeps all. Slices of the same size keep the earlier ones.
pub(crate) fn arrange(slices: Vec<Slice>, limit: usize, order: ChartSliceOrderV1, labels: DataKind) -> Vec<Slice> {
    use std::cmp::Ordering;
    let mut slices = slices;
    if limit > 0 && slices.len() > limit {
        let mut by_size: Vec<usize> = (0..slices.len()).collect();
        by_size.sort_by(|a, b| slices[*b].value.partial_cmp(&slices[*a].value).unwrap_or(Ordering::Equal));
        let mut keep = vec![false; slices.len()];
        by_size.into_iter().take(limit).for_each(|index| keep[index] = true);
        let mut index = 0;
        slices.retain(|_| {
            index += 1;
            keep[index - 1]
        });
    }
    let by_value = |a: &Slice, b: &Slice| b.value.partial_cmp(&a.value).unwrap_or(Ordering::Equal);
    let by_label = |a: &Slice, b: &Slice| compare_categories(labels, &a.key, &b.key);
    match order {
        ChartSliceOrderV1::AsInData => {}
        ChartSliceOrderV1::ValueDescending => slices.sort_by(by_value),
        ChartSliceOrderV1::ValueAscending => slices.sort_by(|a, b| by_value(b, a)),
        ChartSliceOrderV1::LabelAscending => slices.sort_by(by_label),
        ChartSliceOrderV1::LabelDescending => slices.sort_by(|a, b| by_label(b, a)),
    }
    slices
}

/// The slices a series draws, with the filters, limit and order it asks for.
pub(crate) fn slices_of(series: &ChartSeriesV1, result: &QueryResult) -> Vec<Slice> {
    let filters = resolve_filters(result, &series.filters);
    let (slices, labels) = slices_in_data(series, result, &filters);
    arrange(slices, series.entry_limit, series.slice_order, labels)
}

/// Builds what a pie draws from a chart's series, with the series id and entry key of each slice, in
/// order. A series that cannot be drawn adds nothing, and `None` is returned when nothing is left.
/// Rings go from the first series, innermost, outwards.
pub(crate) fn pie_input_with_entries<'a>(
    chart: &crate::state::ChartObjectV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> Option<(ChartInput, Vec<(String, String)>)> {
    let chart_type = chart.chart_type?;
    let mut drawn: Vec<(&ChartSeriesV1, Vec<Slice>)> = Vec::new();
    for series in &chart.series {
        if series.hidden || !series.is_complete(chart_type) {
            continue;
        }
        let Some(result) = result_of(&series.query_key()) else { continue };
        let slices = slices_of(series, result);
        if !slices.is_empty() {
            drawn.push((series, slices));
        }
    }
    if drawn.is_empty() {
        return None;
    }
    // The colours of entries that are not in today's data count as used, so a value that returns
    // finds its colour free.
    let mut colors = ColorPool::new(drawn.iter().flat_map(|(series, _)| series.entries.values().filter_map(|entry| entry.color.clone())));
    let mut slices = Vec::new();
    let mut entry_of_slice = Vec::new();
    for (ring, (series, ring_slices)) in drawn.iter().enumerate() {
        for slice in ring_slices {
            let entry = series.entries.get(&slice.key);
            let color = match entry.and_then(|entry| entry.color.as_ref()) {
                Some(color) => color.clone(),
                None => colors.spare(),
            };
            // The colour is settled above even for a hidden slice, so hiding one moves no other.
            if entry.is_some_and(|entry| entry.hidden) {
                continue;
            }
            let name = match entry.map(|entry| entry.name.trim()).filter(|name| !name.is_empty()) {
                Some(name) => name.to_string(),
                None => slice.key.clone(),
            };
            entry_of_slice.push((series.id.clone(), slice.key.clone()));
            slices.push(PieSlice { name, value: slice.value, color: Some(color), ring });
        }
    }
    if slices.is_empty() {
        return None;
    }
    if super::legend_lists_entries_once(chart) {
        // The outermost ring keeps its text, since that is the one whose labels are outside and read.
        // The library leaves out the legend entry of a slice with no text; the slice is still drawn.
        let entries: Vec<(String, Option<String>)> = slices.iter().map(|slice| (slice.name.clone(), slice.color.clone())).collect();
        for index in super::repeated_legend_entries(&entries, true) {
            slices[index].name.clear();
        }
    }
    let input = PieChartInput { kind: match chart_type {
        crate::state::ChartTypeV1::Funnel => crate::chart_render::RoundKind::Funnel,
        crate::state::ChartTypeV1::Treemap => crate::chart_render::RoundKind::Treemap,
        _ => crate::chart_render::RoundKind::Pie,
    }, slices, title: String::new(), style: crate::chart_style::apply(chart_type, &chart.style), background: chart.background_color.clone() };
    Some((ChartInput::Pie(input), entry_of_slice))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ChartEntryV1, ChartObjectV1, ChartTypeV1, QueryColumnSourceV1, ResultCell, ResultColumn, ResultRow};

    const QUERY: &str = "6f9619ff-8b86-d011-b42d-00cf4fc964ff";

    fn result(rows: &[[&str; 2]]) -> QueryResult {
        QueryResult {
            columns: vec![
                ResultColumn { name: "Region".to_string(), source: None, kind: DataKind::Text },
                ResultColumn { name: "Sales".to_string(), source: None, kind: DataKind::Number },
            ],
            rows: rows.iter().map(|row| ResultRow { values: row.iter().map(|text| ResultCell::value(text.to_string())).collect() }).collect(),
            row_count: rows.len(),
        }
    }

    fn ring(id: &str) -> ChartSeriesV1 {
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut series = ChartSeriesV1 { id: id.to_string(), query_id: QUERY.to_string(), summary: ChartSummaryV1::Sum, ..Default::default() };
        series.set_column(ROLE_LABELS, Some(field("Region")));
        series.set_column(ROLE_VALUES, Some(field("Sales")));
        series
    }

    fn pie(series: Vec<ChartSeriesV1>) -> ChartObjectV1 {
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Pie));
        chart.series = series;
        chart
    }

    fn keys(slices: &[Slice]) -> Vec<&str> {
        slices.iter().map(|slice| slice.key.as_str()).collect()
    }

    #[test]
    fn rows_with_the_same_label_are_one_slice_and_a_slice_needs_a_value_above_nothing() {
        let data = result(&[["North", "10"], ["South", "5"], ["North", "7"], ["East", "x"], ["West", "-3"], ["Mid", "0"], ["Far", ""]]);
        let mut series = ring("a");
        // "As is" would make a slice of each row; a pie has one for each label.
        series.summary = ChartSummaryV1::AsIs;
        let (slices, kind) = slices_in_data(&series, &data, &[]);
        assert_eq!(slices, [Slice { key: "North".into(), value: 17.0 }, Slice { key: "South".into(), value: 5.0 }]);
        assert_eq!(kind, DataKind::Text);
        series.summary = ChartSummaryV1::Max;
        assert_eq!(slices_in_data(&series, &data, &[]).0[0].value, 10.0);
    }

    #[test]
    fn slices_are_put_in_order_and_only_the_biggest_are_kept() {
        let slice = |key: &str, value: f64| Slice { key: key.to_string(), value };
        let slices = vec![slice("b", 5.0), slice("a", 20.0), slice("c", 12.0), slice("10", 1.0), slice("9", 1.0)];
        let order = |order: ChartSliceOrderV1, limit: usize, kind: DataKind| keys(&arrange(slices.clone(), limit, order, kind)).into_iter().map(String::from).collect::<Vec<_>>();
        assert_eq!(order(ChartSliceOrderV1::ValueDescending, 0, DataKind::Text), ["a", "c", "b", "10", "9"], "biggest first, equal ones as they came");
        assert_eq!(order(ChartSliceOrderV1::ValueAscending, 0, DataKind::Text), ["10", "9", "b", "c", "a"], "smallest first, equal ones as they came");
        assert_eq!(order(ChartSliceOrderV1::AsInData, 0, DataKind::Text), ["b", "a", "c", "10", "9"]);
        // Labels of text go by their characters, and numbers by value.
        assert_eq!(order(ChartSliceOrderV1::LabelAscending, 0, DataKind::Text), ["10", "9", "a", "b", "c"]);
        assert_eq!(order(ChartSliceOrderV1::LabelAscending, 0, DataKind::Number), ["9", "10", "b", "a", "c"], "9 before 10, and what is not a number last");
        assert_eq!(order(ChartSliceOrderV1::LabelDescending, 0, DataKind::Text), ["c", "b", "a", "9", "10"]);
        // The limit keeps the biggest, then they are put in order.
        assert_eq!(order(ChartSliceOrderV1::LabelAscending, 3, DataKind::Text), ["a", "b", "c"]);
        assert_eq!(order(ChartSliceOrderV1::ValueDescending, 2, DataKind::Text), ["a", "c"]);
    }

    #[test]
    fn rings_go_from_the_first_series_outwards_and_a_slice_has_the_colour_and_name_of_its_entry() {
        let inner = result(&[["North", "10"], ["South", "30"]]);
        let outer = result(&[["North", "5"], ["South", "6"], ["East", "9"]]);
        let mut chart = pie(vec![ring("a"), ring("b")]);
        chart.series[1].query_id = "11111111-1111-1111-1111-111111111111".to_string();
        chart.series[0].entries.insert("South".to_string(), ChartEntryV1 { color: Some("#112233".to_string()), name: "Southern".to_string(), ..Default::default() });
        let lookup = |key: &str| match key {
            QUERY => Some(&inner),
            "11111111-1111-1111-1111-111111111111" => Some(&outer),
            _ => None,
        };
        let (input, entries) = pie_input_with_entries(&chart, &lookup).unwrap();
        let ChartInput::Pie(input) = input else { panic!("a pie") };
        let names: Vec<(&str, usize)> = input.slices.iter().map(|slice| (slice.name.as_str(), slice.ring)).collect();
        // Biggest first within a ring: South is bigger than North in the first and East than South in the second.
        assert_eq!(names, [("Southern", 0), ("North", 0), ("East", 1), ("South", 1), ("North", 1)]);
        assert_eq!(entries[0], ("a".to_string(), "South".to_string()));
        assert_eq!(input.slices[0].color.as_deref(), Some("#112233"));
        // The other slices take free palette colours, none the same as another or as the chosen one.
        let colors: Vec<&str> = input.slices.iter().filter_map(|slice| slice.color.as_deref()).collect();
        let mut unique = colors.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), colors.len());
    }

    #[test]
    fn a_hidden_slice_is_not_drawn_and_moves_no_colour_and_nothing_drawn_gives_none() {
        let data = result(&[["North", "10"], ["South", "30"], ["East", "20"]]);
        let lookup = |key: &str| (key == QUERY).then_some(&data);
        let mut chart = pie(vec![ring("a")]);
        let before = pie_input_with_entries(&chart, &lookup).unwrap().0;
        let ChartInput::Pie(before) = before else { panic!() };
        let east_before = before.slices.iter().find(|slice| slice.name == "East").unwrap().color.clone();
        chart.series[0].entries.insert("South".to_string(), ChartEntryV1 { hidden: true, ..Default::default() });
        let ChartInput::Pie(after) = pie_input_with_entries(&chart, &lookup).unwrap().0 else { panic!() };
        assert_eq!(after.slices.iter().map(|slice| slice.name.as_str()).collect::<Vec<_>>(), ["East", "North"]);
        assert_eq!(after.slices[0].color, east_before, "hiding South gives East no other colour");
        for key in ["North", "East"] {
            chart.series[0].entries.insert(key.to_string(), ChartEntryV1 { hidden: true, ..Default::default() });
        }
        assert!(pie_input_with_entries(&chart, &lookup).is_none());
        chart.series[0].hidden = true;
        assert!(pie_input_with_entries(&chart, &lookup).is_none());
    }

    #[test]
    fn rings_with_a_slice_of_the_same_text_and_colour_list_it_once_and_keep_the_outermost() {
        let data = result(&[["North", "10"], ["South", "30"]]);
        let lookup = |key: &str| (key == QUERY || key == "11111111-1111-1111-1111-111111111111").then_some(&data);
        let mut chart = pie(vec![ring("a"), ring("b")]);
        chart.series[1].query_id = "11111111-1111-1111-1111-111111111111".to_string();
        // Different colours by default: the user makes North the same in both rings.
        for series in &mut chart.series {
            series.entries.insert("North".to_string(), ChartEntryV1 { color: Some("#abcdef".to_string()), ..Default::default() });
        }
        let names = |chart: &ChartObjectV1| {
            let ChartInput::Pie(input) = pie_input_with_entries(chart, &lookup).unwrap().0 else { panic!("a pie") };
            input.slices.iter().map(|slice| (slice.name.clone(), slice.ring)).collect::<Vec<_>>()
        };
        let all = [("South", 0), ("North", 0), ("South", 1), ("North", 1)].map(|(name, ring)| (name.to_string(), ring));
        // Off by default: every slice has its text, and every one is in the legend.
        assert_eq!(names(&chart), all);
        chart.style.insert(crate::chart_style::ID_LEGEND_UNIQUE.to_string(), serde_json::json!(true));
        // South is a different colour in each ring, so both stay; North is the same, so the inner one is dropped
        // from the legend by having no text, and all four slices are still there.
        assert_eq!(names(&chart), [("South".to_string(), 0), (String::new(), 0), ("South".to_string(), 1), ("North".to_string(), 1)]);
    }

    #[test]
    fn a_ring_with_a_limit_lists_and_draws_only_its_biggest_slices() {
        let data = result(&[["North", "10"], ["South", "30"], ["East", "20"]]);
        let mut series = ring("a");
        series.entry_limit = 2;
        assert_eq!(super::super::entry_keys(&series, ChartTypeV1::Pie, &data), ["South", "East"]);
        assert_eq!(super::super::entry_keys_in_data(&series, ChartTypeV1::Pie, &data), ["North", "South", "East"]);
        series.slice_order = ChartSliceOrderV1::LabelAscending;
        assert_eq!(super::super::entry_keys(&series, ChartTypeV1::Pie, &data), ["East", "South"]);
    }
}
