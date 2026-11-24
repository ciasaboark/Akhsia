//! What a scatter chart draws from its series.
//!
//! A series is a set of points, one for each row: where it is along the bottom (the first number) and up
//! the side (the second), and, for a bubble chart, how big it is. With a group-by the series makes a set
//! of points for each different group value, each with a colour and marker of its own.

use crate::chart_render::{ChartInput, PointSet, ScatterChartInput};
use crate::state::{ChartSeriesV1, QueryResult, ROLE_CATEGORIES, ROLE_SIZE, ROLE_SPLIT_BY, ROLE_VALUES};

use super::{BLANK_GROUP, ColorPool, ResolvedFilter, column_index, compare_group_values, resolve_filters, row_passes};

/// One point of a scatter chart.
pub(crate) type Point = (f64, f64, Option<f64>);

/// The points of one group value of a series.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Group {
    /// The group values joined with " · "; empty for a series without a group.
    pub(crate) key: String,
    pub(crate) points: Vec<Point>,
}

fn number(text: Option<&str>) -> Option<f64> {
    text.and_then(|text| text.trim().parse::<f64>().ok()).filter(|number| number.is_finite())
}

/// Reads the points a series makes from a result: a row is a point when both its numbers are numbers,
/// and its size is kept when it has one. The groups are sorted by their values, the way lines are. A
/// series that cannot be read from the result makes none.
pub(crate) fn groups_in_data(series: &ChartSeriesV1, result: &QueryResult, filters: &[ResolvedFilter<'_>]) -> Vec<Group> {
    let lookup = |role: &str| series.column(role).and_then(|source| column_index(result, source));
    let (Some(x), Some(y)) = (lookup(ROLE_CATEGORIES), lookup(ROLE_VALUES)) else {
        return Vec::new();
    };
    let size = lookup(ROLE_SIZE);
    let by: Vec<usize> = series.columns(ROLE_SPLIT_BY).iter().filter_map(|source| column_index(result, source)).collect();
    let mut groups: Vec<(Vec<String>, Vec<Point>)> = Vec::new();
    for row in result.rows.iter().filter(|row| row_passes(row, filters)) {
        let cell = |index: usize| row.values.get(index).and_then(|cell| cell.text.as_deref());
        let (Some(px), Some(py)) = (number(cell(x)), number(cell(y))) else { continue };
        let key: Vec<String> = by.iter().map(|index| cell(*index).map_or_else(|| String::from(BLANK_GROUP), str::to_string)).collect();
        let point = (px, py, size.and_then(|index| number(cell(index))));
        match groups.iter_mut().find(|(known, _)| *known == key) {
            Some((_, points)) => points.push(point),
            None => groups.push((key, vec![point])),
        }
    }
    groups.sort_by(|a, b| a.0.iter().zip(&b.0).map(|(x, y)| compare_group_values(x, y)).find(|order| order.is_ne()).unwrap_or(std::cmp::Ordering::Equal));
    groups.into_iter().map(|(key, points)| Group { key: key.join(" \u{b7} "), points }).collect()
}

/// The groups a series draws, with its filters.
pub(crate) fn groups_of(series: &ChartSeriesV1, result: &QueryResult) -> Vec<Group> {
    groups_in_data(series, result, &resolve_filters(result, &series.filters))
}

/// Builds what a scatter chart draws from a chart's series, with the series id and entry key of each
/// set of points, in order. A series that cannot be drawn adds nothing, and `None` is returned when
/// nothing is left. The sets are coloured like the lines of a line chart: an entry's own colour, or the
/// first of the palette that is free.
pub(crate) fn scatter_input_with_entries<'a>(
    chart: &crate::state::ChartObjectV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> Option<(ChartInput, Vec<(String, String)>)> {
    let chart_type = chart.chart_type?;
    let mut drawn: Vec<(&ChartSeriesV1, Vec<Group>)> = Vec::new();
    for series in &chart.series {
        if series.hidden || !series.is_complete(chart_type) {
            continue;
        }
        let Some(result) = result_of(&series.query_key()) else { continue };
        let groups = groups_of(series, result);
        if !groups.is_empty() {
            drawn.push((series, groups));
        }
    }
    if drawn.is_empty() {
        return None;
    }
    let several = drawn.len() > 1;
    let bubble = drawn.iter().any(|(series, _)| series.column(ROLE_SIZE).is_some());
    let mut colors = ColorPool::new(
        drawn.iter().flat_map(|(series, _)| series.color.iter().cloned().chain(series.entries.values().filter_map(|entry| entry.color.clone()))),
    );
    let mut sets = Vec::new();
    let mut entries = Vec::new();
    for (series, groups) in &drawn {
        for (position, group) in groups.iter().enumerate() {
            let entry = series.entries.get(&group.key);
            let color = match (entry.and_then(|entry| entry.color.as_ref()), position, &series.color) {
                (Some(color), _, _) => color.clone(),
                (None, 0, Some(color)) => color.clone(),
                _ => colors.spare(),
            };
            // The colour is settled above even for a hidden set, so hiding one moves no other.
            if entry.is_some_and(|entry| entry.hidden) {
                continue;
            }
            let style = crate::chart_style::series_style_over(&chart.series_style, &series.style);
            let style = match entry {
                Some(entry) => crate::chart_style::series_style_over(&style, &entry.style),
                None => style,
            };
            let name = match entry.map(|entry| entry.name.trim()).filter(|name| !name.is_empty()) {
                Some(name) => name.to_string(),
                None => super::line_name(series, &group.key, several),
            };
            entries.push((series.id.clone(), group.key.clone()));
            sets.push(PointSet { name, color: Some(color), points: group.points.clone(), style: crate::chart_style::apply_series(chart_type, &style) });
        }
    }
    if sets.is_empty() {
        return None;
    }
    if super::legend_lists_entries_once(chart) {
        let listed: Vec<(String, Option<String>)> = sets.iter().map(|set| (set.name.clone(), set.color.clone())).collect();
        for index in super::repeated_legend_entries(&listed, false) {
            sets[index].name.clear();
        }
    }
    let mut style = crate::chart_style::apply(chart_type, &chart.style);
    if chart.style.get(crate::chart_style::ID_FROM_ZERO).and_then(serde_json::Value::as_bool) != Some(true) {
        // The scales fit the points, unless the user set an end of one: the library's own are from zero,
        // which leaves most of the plot empty when the points are far from it.
        let all = || sets.iter().flat_map(|set| set.points.iter());
        fit_scale(&mut style.x_value_axis, all().map(|point| point.0));
        fit_scale(&mut style.y_axis, all().map(|point| point.1));
    }
    let input = ScatterChartInput {
        sets,
        bubble,
        title: String::new(),
        x_prefix: chart.style_text(&crate::chart_style::x_value_id(crate::chart_style::ID_Y_PREFIX)),
        x_suffix: chart.style_text(&crate::chart_style::x_value_id(crate::chart_style::ID_Y_SUFFIX)),
        y_prefix: chart.style_text(crate::state::STYLE_Y_PREFIX),
        y_suffix: chart.style_text(crate::state::STYLE_Y_SUFFIX),
        style,
        background: chart.background_color.clone(),
    };
    Some((ChartInput::Scatter(input), entries))
}

/// Gives a scale the ends that fit some values, with a little room, at round numbers: an end the user
/// has set is left as it is.
pub(crate) fn fit_scale(axis: &mut serde_json::Map<String, serde_json::Value>, values: impl Iterator<Item = f64>) {
    let (low, high) = values.fold((f64::MAX, f64::MIN), |(low, high), value| (low.min(value), high.max(value)));
    if low > high {
        return;
    }
    // Values that are all the same still need a scale with a width.
    let (low, high) = if high - low < 1e-9 { (low - low.abs().max(1.0) * 0.1, high + high.abs().max(1.0) * 0.1) } else { (low, high) };
    let range = high - low;
    // The library divides a scale into equal parts, so the labels are round when the parts are: a step of
    // 1, 2, 2.5 or 5 times a power of ten, with the room that holds the values and a little more.
    let (padded_low, padded_high) = (low - range * 0.04, high + range * 0.04);
    let power = 10f64.powf((range / SCALE_DIVISIONS).log10().floor());
    let (start, end) = [1.0, 2.0, 2.5, 5.0, 10.0, 20.0, 25.0, 50.0]
        .into_iter()
        .map(|multiple| multiple * power)
        .map(|step| {
            let start = (padded_low / step).floor() * step;
            (start, start + step * SCALE_DIVISIONS)
        })
        .find(|(_, end)| *end >= padded_high)
        .unwrap_or((padded_low, padded_high));
    if !axis.contains_key("axis_min") {
        axis.insert("axis_min".to_string(), serde_json::json!(start));
    }
    if !axis.contains_key("axis_max") {
        axis.insert("axis_max".to_string(), serde_json::json!(end));
    }
}

/// How many parts the library divides a scale into.
const SCALE_DIVISIONS: f64 = 6.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formatting::DataKind;
    use crate::state::{ChartEntryV1, ChartObjectV1, ChartTypeV1, QueryColumnSourceV1, ResultCell, ResultColumn, ResultRow};

    const QUERY: &str = "6f9619ff-8b86-d011-b42d-00cf4fc964ff";

    fn result(rows: &[[&str; 4]]) -> QueryResult {
        let column = |name: &str, kind| ResultColumn { name: name.to_string(), source: None, kind };
        QueryResult {
            columns: vec![column("Height", DataKind::Number), column("Weight", DataKind::Number), column("Age", DataKind::Number), column("Team", DataKind::Text)],
            rows: rows.iter().map(|row| ResultRow { values: row.iter().map(|text| if text.is_empty() { ResultCell::null() } else { ResultCell::value(text.to_string()) }).collect() }).collect(),
            row_count: rows.len(),
        }
    }

    fn set(with_size: bool, with_groups: bool) -> ChartSeriesV1 {
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut series = ChartSeriesV1 { id: "s".to_string(), query_id: QUERY.to_string(), ..Default::default() };
        series.set_column(ROLE_CATEGORIES, Some(field("Height")));
        series.set_column(ROLE_VALUES, Some(field("Weight")));
        if with_size {
            series.set_column(ROLE_SIZE, Some(field("Age")));
        }
        if with_groups {
            series.set_columns(ROLE_SPLIT_BY, vec![field("Team")]);
        }
        series
    }

    #[test]
    fn a_row_with_two_numbers_is_a_point_and_a_group_value_is_a_set_of_points() {
        let data = result(&[["170", "65", "30", "Blue"], ["x", "70", "25", "Blue"], ["180", "80", "", "Red"], ["175", "", "40", "Red"], ["160", "55", "20", "Blue"]]);
        let groups = groups_in_data(&set(true, true), &data, &[]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0], Group { key: "Blue".into(), points: vec![(170.0, 65.0, Some(30.0)), (160.0, 55.0, Some(20.0))] }, "a row with no number for x is not a point");
        assert_eq!(groups[1], Group { key: "Red".into(), points: vec![(180.0, 80.0, None)] }, "a point with no size has none, and one with no y is not a point");
        // Without a group there is one set, with no key; without a size no point has one.
        let one = groups_in_data(&set(false, false), &data, &[]);
        assert_eq!((one.len(), one[0].key.as_str(), one[0].points.len()), (1, "", 3));
        assert!(one[0].points.iter().all(|point| point.2.is_none()));
    }

    /// Draws a scatter chart from a result, all the way, when `AKHSIA_SCATTER_PIPELINE_PNG` names a file.
    #[test]
    fn writes_a_scatter_chart_made_from_a_result_for_inspection() {
        let Ok(path) = std::env::var("AKHSIA_SCATTER_PIPELINE_PNG") else { return };
        let rows: Vec<[String; 4]> = (0..40)
            .map(|index| {
                let team = if index % 2 == 0 { "Blue" } else { "Red" };
                let height = 150.0 + f64::from(index) * 1.1;
                let weight = 45.0 + (height - 150.0) * 0.9 + f64::from((index * 7) % 11);
                [format!("{height:.1}"), format!("{weight:.1}"), format!("{}", 20 + index % 15), team.to_string()]
            })
            .collect();
        let data = QueryResult {
            columns: vec![
                ResultColumn { name: "Height".to_string(), source: None, kind: DataKind::Number },
                ResultColumn { name: "Weight".to_string(), source: None, kind: DataKind::Number },
                ResultColumn { name: "Age".to_string(), source: None, kind: DataKind::Number },
                ResultColumn { name: "Team".to_string(), source: None, kind: DataKind::Text },
            ],
            rows: rows.iter().map(|row| ResultRow { values: row.iter().map(|text| ResultCell::value(text.clone())).collect() }).collect(),
            row_count: rows.len(),
        };
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Scatter));
        chart.series = vec![set(false, true)];
        chart.style.insert("title.text".to_string(), serde_json::json!("Weight by height"));
        chart.style.insert("scatter.trend".to_string(), serde_json::json!("linear"));
        chart.style.insert("x_value.title".to_string(), serde_json::json!("Height (cm)"));
        chart.style.insert("y_axis.title".to_string(), serde_json::json!("Weight (kg)"));
        let input = super::super::chart_input(&chart, &|key| (key == QUERY).then_some(&data)).unwrap();
        let png = crate::chart_render::render_chart_png(&input, 420.0, 280.0, crate::chart_render::PRINT_PIXELS_PER_POINT).unwrap();
        std::fs::write(path, png).unwrap();
    }

    #[test]
    fn the_scales_fit_the_points_at_round_numbers_unless_an_end_is_set_or_they_start_at_zero() {
        let fitted = |values: &[f64], preset: &[(&str, f64)]| {
            let mut axis = serde_json::Map::new();
            for (key, value) in preset {
                axis.insert(key.to_string(), serde_json::json!(value));
            }
            fit_scale(&mut axis, values.iter().copied());
            (axis["axis_min"].as_f64().unwrap(), axis["axis_max"].as_f64().unwrap())
        };
        let (low, high) = fitted(&[152.0, 171.0, 188.0], &[]);
        assert!((140.0..=152.0).contains(&low) && (188.0..=215.0).contains(&high), "{low} to {high}");
        assert_eq!(((high - low) / 6.0) % 0.5, 0.0, "six equal parts of a round size: {low} to {high}");
        // A value the user set stays, and the other end still fits.
        let (low, high) = fitted(&[152.0, 188.0], &[("axis_min", 0.0)]);
        assert_eq!(low, 0.0);
        assert!((188.0..=215.0).contains(&high));
        // Points that are all the same still make a scale with a width; small numbers and negative ones fit too.
        let (low, high) = fitted(&[7.0, 7.0], &[]);
        assert!(low < 7.0 && high > 7.0, "{low} to {high}");
        let (low, high) = fitted(&[-0.4, 0.3, 0.9], &[]);
        assert!(low <= -0.4 && low > -1.0 && (0.9..2.0).contains(&high), "{low} to {high}");
    }

    #[test]
    fn a_scatter_chart_has_a_set_of_points_for_each_entry_with_its_colour_and_marker() {
        let data = result(&[["170", "65", "30", "Blue"], ["180", "80", "25", "Red"], ["160", "55", "20", "Blue"]]);
        let lookup = |key: &str| (key == QUERY).then_some(&data);
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Scatter));
        chart.series = vec![set(false, true)];
        chart.series[0].entries.insert("Red".to_string(), ChartEntryV1 { color: Some("#cc0000".to_string()), name: "Reds".to_string(), style: [("series.marker".to_string(), serde_json::json!("triangle"))].into(), ..Default::default() });
        let (input, entries) = scatter_input_with_entries(&chart, &lookup).unwrap();
        let ChartInput::Scatter(input) = input else { panic!("a scatter chart") };
        assert!(!input.bubble, "with no size the points are plain");
        let seen: Vec<(&str, usize, Option<&str>)> = input.sets.iter().map(|set| (set.name.as_str(), set.points.len(), set.color.as_deref())).collect();
        assert_eq!(seen[0].0, "Blue");
        assert_eq!(seen[0].1, 2);
        assert_eq!(seen[1], ("Reds", 1, Some("#cc0000")));
        assert!(input.sets[1].style.contains_key("symbol"), "the marker of an entry");
        assert!(input.sets[0].style.is_empty());
        assert_eq!(entries, [("s".to_string(), "Blue".to_string()), ("s".to_string(), "Red".to_string())]);
        // A hidden set is not drawn and moves no colour.
        let blue = input.sets[0].color.clone();
        chart.series[0].entries.insert("Red".to_string(), ChartEntryV1 { hidden: true, ..Default::default() });
        let ChartInput::Scatter(without) = scatter_input_with_entries(&chart, &lookup).unwrap().0 else { panic!() };
        assert_eq!((without.sets.len(), without.sets[0].color.clone()), (1, blue));
        // A series with a size makes bubbles.
        chart.series = vec![set(true, false)];
        let ChartInput::Scatter(bubbles) = scatter_input_with_entries(&chart, &lookup).unwrap().0 else { panic!() };
        assert!(bubbles.bubble);
        // With nothing to draw there is no chart.
        chart.series[0].hidden = true;
        assert!(scatter_input_with_entries(&chart, &lookup).is_none());
    }
}
