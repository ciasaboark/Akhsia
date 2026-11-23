//! What a chart makes of a query's result: which of its columns a series can use, the columns a
//! new series starts with, and a check of how many points a series would draw.
//!
//! Everything here works on plain values, so it can be tested without a window.

use crate::chart_render::{ChartSeries, AxisChartInput};
use crate::formatting::DataKind;
use crate::state::{
    BLANK_VALUE, ChartFilterV1, ChartSummaryV1, ChartTypeV1, QueryColumnSourceV1, QueryResult, ROLE_CATEGORIES, ROLE_LABELS,
    ROLE_VALUES, RoleColumnV1,
};

/// Returns the position of the result column a saved column refers to. A column is found by its
/// source (the expression it reads) when it has one, and by its name otherwise.
pub(crate) fn column_index(result: &QueryResult, source: &QueryColumnSourceV1) -> Option<usize> {
    let QueryColumnSourceV1::Field { source_id, name } = source else {
        return None;
    };
    source_id
        .as_deref()
        .and_then(|id| result.columns.iter().position(|column| column.source.as_deref() == Some(id)))
        .or_else(|| result.columns.iter().position(|column| &column.name == name))
}

/// Returns the saved form of the result column at a position.
pub(crate) fn column_source(result: &QueryResult, index: usize) -> Option<QueryColumnSourceV1> {
    result.columns.get(index).map(|column| QueryColumnSourceV1::Field {
        source_id: column.source.clone(),
        name: column.name.clone(),
    })
}

/// Whether a column of this kind can be a role's column. A column whose kind is not known yet is
/// let through, since its values decide.
pub(crate) fn kind_fits(column: RoleColumnV1, kind: DataKind) -> bool {
    match column {
        RoleColumnV1::Any => true,
        RoleColumnV1::Numeric => matches!(kind, DataKind::Number | DataKind::Unknown),
    }
}

/// Returns the ways rows can be combined into one value for a column of a kind. Any column can be
/// counted, but only numbers can be added up, averaged or compared, and rows that are left as they
/// are need numbers to draw. A column whose kind is not known yet is let through, since its values
/// decide.
pub(crate) fn summaries_for(kind: DataKind) -> &'static [ChartSummaryV1] {
    if matches!(kind, DataKind::Number | DataKind::Unknown) { &ChartSummaryV1::ALL } else { &[ChartSummaryV1::Count] }
}

/// Returns the positions of the columns a role can use.
pub(crate) fn columns_for_role(result: &QueryResult, column: RoleColumnV1) -> Vec<usize> {
    result
        .columns
        .iter()
        .enumerate()
        .filter(|(_, candidate)| kind_fits(column, candidate.kind))
        .map(|(index, _)| index)
        .collect()
}

mod gauge;
mod heatmap;
mod histogram;
mod pie;
mod scatter;
mod waterfall;
pub(crate) use gauge::value_of as dial_value;
pub(crate) use pie::slices_of;

/// Returns which of the legend entries repeat another with the same text and colour, so that only the
/// first of each (or the last, with `keep_last`) is listed. An entry without text is not listed anyway.
pub(crate) fn repeated_legend_entries(entries: &[(String, Option<String>)], keep_last: bool) -> Vec<usize> {
    let mut seen: Vec<&(String, Option<String>)> = Vec::new();
    let mut repeated = Vec::new();
    let order: Vec<usize> = if keep_last { (0..entries.len()).rev().collect() } else { (0..entries.len()).collect() };
    for index in order {
        let entry = &entries[index];
        if entry.0.is_empty() {
            continue;
        }
        if seen.contains(&entry) {
            repeated.push(index);
        } else {
            seen.push(entry);
        }
    }
    repeated.sort_unstable();
    repeated
}

/// Returns which chart on axes a chart type is drawn as.
fn axis_kind(chart_type: crate::state::ChartTypeV1) -> crate::chart_render::AxisKind {
    use crate::chart_render::AxisKind;
    match chart_type {
        crate::state::ChartTypeV1::HorizontalBar => AxisKind::HorizontalBar,
        crate::state::ChartTypeV1::Bar => AxisKind::Bar,
        crate::state::ChartTypeV1::Waterfall => AxisKind::Waterfall,
        crate::state::ChartTypeV1::Radar => AxisKind::Radar,
        _ => AxisKind::Line,
    }
}

/// Returns how the bars or areas of a chart stand together. Only bars and areas stack.
pub(super) fn stacking_of(chart: &crate::state::ChartObjectV1) -> crate::chart_render::Stacking {
    use crate::chart_render::Stacking;
    let id = match chart.chart_type {
        Some(crate::state::ChartTypeV1::Bar | crate::state::ChartTypeV1::HorizontalBar) => crate::chart_style::ID_STACKING,
        Some(crate::state::ChartTypeV1::Area) => crate::chart_style::ID_AREA_STACKING,
        Some(crate::state::ChartTypeV1::Histogram) => crate::chart_style::ID_HISTOGRAM_STACKING,
        _ => return Stacking::SideBySide,
    };
    match chart.style.get(id).and_then(serde_json::Value::as_str) {
        Some("stack") => Stacking::Stacked,
        Some("percent") => Stacking::Shares,
        _ => Stacking::SideBySide,
    }
}

/// Whether the chart lists legend entries with the same text and colour once.
pub(crate) fn legend_lists_entries_once(chart: &crate::state::ChartObjectV1) -> bool {
    chart.style.get(crate::chart_style::ID_LEGEND_UNIQUE).and_then(serde_json::Value::as_bool).unwrap_or(false)
}

/// Hands out the colours of a chart's entries that have none of their own: the first colours of the
/// palette that nothing uses, in order, and, once they are all used, those that come up in turn.
pub(crate) struct ColorPool {
    taken: Vec<String>,
    /// How far into the palette the colours that had to be reused have got.
    reused: usize,
}

impl ColorPool {
    /// Starts a pool that knows which colours are already used.
    pub(crate) fn new(taken: impl IntoIterator<Item = String>) -> Self {
        Self { taken: taken.into_iter().collect(), reused: 0 }
    }

    /// Returns the next colour that nothing uses, and marks it used.
    pub(crate) fn spare(&mut self) -> String {
        let palette = &crate::state::SERIES_PALETTE;
        let color = match palette.iter().find(|color| !self.taken.iter().any(|used| used == **color)) {
            Some(color) => color.to_string(),
            None => {
                self.reused += 1;
                palette[self.reused % palette.len()].to_string()
            }
        };
        self.taken.push(color.clone());
        color
    }
}

/// Returns the column each role starts with for a result: the first date or time column for the
/// categories, or, without one, the first column that is not a number (or the first column), and
/// the first number that is not already taken for the values. Roles that are optional start empty.
pub(crate) fn default_columns(result: &QueryResult, chart_type: ChartTypeV1) -> Vec<(&'static str, usize)> {
    // A scatter chart puts each point by two numbers: the first two columns that are numbers.
    if chart_type == ChartTypeV1::Scatter {
        let mut numbers = (0..result.columns.len()).filter(|index| result.columns[*index].kind == DataKind::Number);
        return match (numbers.next(), numbers.next()) {
            (Some(x), Some(y)) => vec![(ROLE_CATEGORIES, x), (ROLE_VALUES, y)],
            (Some(x), None) => vec![(ROLE_CATEGORIES, x)],
            _ => Vec::new(),
        };
    }
    let mut chosen: Vec<(&'static str, usize)> = Vec::new();
    let label_role = chart_type
        .roles()
        .iter()
        .find(|role| role.id == ROLE_CATEGORIES || role.id == ROLE_LABELS)
        .map(|role| role.id);
    let is_number = |index: usize| result.columns[index].kind == DataKind::Number;
    let is_moment = |index: usize| matches!(result.columns[index].kind, DataKind::Date | DataKind::Time | DataKind::DateTime);
    let categories = (0..result.columns.len())
        .find(|index| is_moment(*index))
        .or_else(|| (0..result.columns.len()).find(|index| !is_number(*index)))
        .or_else(|| (!result.columns.is_empty()).then_some(0));
    if let (Some(role), Some(index)) = (label_role, categories) {
        chosen.push((role, index));
    }
    let taken = categories;
    let values = (0..result.columns.len())
        .find(|index| Some(*index) != taken && result.columns[*index].kind == DataKind::Number)
        .or_else(|| (0..result.columns.len()).find(|index| Some(*index) != taken && kind_fits(RoleColumnV1::Numeric, result.columns[*index].kind)))
        // With no number to draw, any other column can still be counted.
        .or_else(|| (0..result.columns.len()).find(|index| Some(*index) != taken));
    if let Some(index) = values {
        chosen.push((ROLE_VALUES, index));
    }
    chosen
}

/// Keeps the best `limit` of some lines by what `rank` says, in the order they came in. A limit of
/// zero keeps them all. A line with no value to rank by comes last, and lines that rank the same keep
/// the earlier ones first.
pub(crate) fn limit_lines(lines: Vec<ChartLine>, limit: usize, rank: crate::state::ChartRankV1) -> Vec<ChartLine> {
    use crate::state::ChartRankV1 as Rank;
    if limit == 0 || lines.len() <= limit {
        return lines;
    }
    let score = |line: &ChartLine| -> Option<f64> {
        let values = line.points.iter().filter_map(|point| point.value);
        match rank {
            Rank::Highest => values.fold(None, |best: Option<f64>, value| Some(best.map_or(value, |best| best.max(value)))),
            Rank::Total => line.points.iter().any(|point| point.value.is_some()).then(|| values.sum()),
            Rank::Latest => values.last(),
        }
    };
    let mut order: Vec<usize> = (0..lines.len()).collect();
    let scores: Vec<Option<f64>> = lines.iter().map(score).collect();
    order.sort_by(|a, b| match (scores[*a], scores[*b]) {
        (Some(a), Some(b)) => b.partial_cmp(&a).unwrap_or(std::cmp::Ordering::Equal),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    let mut kept: Vec<usize> = order.into_iter().take(limit).collect();
    kept.sort_unstable();
    let mut lines: Vec<Option<ChartLine>> = lines.into_iter().map(Some).collect();
    kept.into_iter().filter_map(|index| lines[index].take()).collect()
}

/// Compares two categories of a column of a kind, to put them in order. Numbers go by value, dates
/// and times by when they are, and anything else by its text as written, without regard to case
/// and without reading a number or a date into it. What cannot be read as its kind comes last.
pub(crate) fn compare_categories(kind: DataKind, a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn by_key<K: PartialOrd>(a: Option<K>, b: Option<K>) -> Ordering {
        match (a, b) {
            (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
    }
    let moment = |text: &str| {
        crate::formatting::parse_temporal(text).map(|parts| (parts.year, parts.month, parts.day, parts.hour, parts.minute, parts.second, parts.millis))
    };
    match kind {
        DataKind::Number => by_key(a.trim().parse::<f64>().ok(), b.trim().parse::<f64>().ok()),
        DataKind::Date | DataKind::Time | DataKind::DateTime => by_key(moment(a), moment(b)),
        _ => a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)),
    }
}

/// One point of a line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChartPoint {
    /// The category the point is at, as text.
    pub(crate) category: String,
    /// The value, or `None` where there is none to draw.
    pub(crate) value: Option<f64>,
}

/// One line a series draws: a series with no group is one line, and a series with groups is one
/// line for each different combination of the group columns.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChartLine {
    /// The group values the line is for, joined with " · "; empty for a series with no group.
    pub(crate) group: String,
    /// The points, in the order their categories first appear.
    pub(crate) points: Vec<ChartPoint>,
}

/// Compares two group values so that numbers sort as numbers and text sorts without regard to case.
pub(crate) fn compare_group_values(a: &str, b: &str) -> std::cmp::Ordering {
    // Numbers come first, then text, then the blank.
    let rank = |value: &str| match (value == BLANK_GROUP, value.trim().parse::<f64>().is_ok()) {
        (true, _) => 2,
        (false, true) => 0,
        (false, false) => 1,
    };
    rank(a).cmp(&rank(b)).then_with(|| match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
        _ => a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)),
    })
}

/// What a line is called when its group has no value.
const BLANK_GROUP: &str = BLANK_VALUE;

/// A filter with its column found in a result.
#[derive(Clone, Debug)]
pub(crate) struct ResolvedFilter<'a> {
    /// The position of the column in the result.
    pub(crate) column: usize,
    /// The filter.
    pub(crate) filter: &'a ChartFilterV1,
    /// Its rules, worked out for this column and today.
    pub(crate) rules: Option<crate::chart_rules::CompiledRules>,
}

/// Finds the columns of a series' filters in a result. A filter whose column is not in the result
/// is left out.
pub(crate) fn resolve_filters<'a>(result: &QueryResult, filters: &'a [ChartFilterV1]) -> Vec<ResolvedFilter<'a>> {
    resolve_filters_on(result, filters, chrono::Local::now().date_naive())
}

/// Like [`resolve_filters`], with relative dates such as "this week" counted from `today`.
pub(crate) fn resolve_filters_on<'a>(result: &QueryResult, filters: &'a [ChartFilterV1], today: chrono::NaiveDate) -> Vec<ResolvedFilter<'a>> {
    filters
        .iter()
        .filter_map(|filter| {
            let column = column_index(result, &filter.column)?;
            let rules = filter.rules.as_ref().filter(|rules| !rules.rules.is_empty()).map(|rules| crate::chart_rules::compile(rules, result, column, today));
            Some(ResolvedFilter { column, filter, rules })
        })
        .collect()
}

/// Whether a row passes every filter.
fn row_passes(row: &crate::state::ResultRow, filters: &[ResolvedFilter<'_>]) -> bool {
    filters.iter().all(|resolved| {
        let value = row.values.get(resolved.column).and_then(|cell| cell.text.as_deref());
        resolved.rules.as_ref().is_none_or(|rules| rules.passes(value)) && resolved.filter.passes(value)
    })
}

/// Returns the values a column has, sorted as groups are, with blanks called [`BLANK_VALUE`], for
/// choosing among in a filter. At most `limit` are returned; the second part says whether there
/// were more.
pub(crate) fn distinct_values(result: &QueryResult, column: usize, limit: usize) -> (Vec<String>, bool) {
    distinct_values_passing(result, column, limit, None)
}

/// Like [`distinct_values`], for the values that pass `rules` only, which is what a filter's list
/// shows once it has rules.
pub(crate) fn distinct_values_passing(
    result: &QueryResult,
    column: usize,
    limit: usize,
    rules: Option<&crate::chart_rules::CompiledRules>,
) -> (Vec<String>, bool) {
    let mut values: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for row in &result.rows {
        let cell = row.values.get(column).and_then(|cell| cell.text.as_deref());
        if rules.is_some_and(|rules| !rules.passes(cell)) {
            continue;
        }
        let value = cell.unwrap_or(BLANK_VALUE);
        if seen.insert(value) {
            values.push(value.to_string());
        }
    }
    values.sort_by(|a, b| compare_group_values(a, b));
    let more = values.len() > limit;
    values.truncate(limit);
    (values, more)
}

/// Combines the values of one point.
fn combine(summary: ChartSummaryV1, values: &[f64], rows: usize) -> Option<f64> {
    match summary {
        ChartSummaryV1::Count => Some(rows as f64),
        _ if values.is_empty() => None,
        ChartSummaryV1::AsIs | ChartSummaryV1::Sum => Some(values.iter().sum()),
        ChartSummaryV1::Average => Some(values.iter().sum::<f64>() / values.len() as f64),
        ChartSummaryV1::Min => values.iter().copied().reduce(f64::min),
        ChartSummaryV1::Max => values.iter().copied().reduce(f64::max),
    }
}

/// Turns a result into the lines a series draws.
///
/// Rows are walked once. A row that fails a filter is left out, and so is a row with no category. Rows that share the values of the
/// group columns belong to one line; the lines are sorted by those values, in the order the group
/// columns are listed. Within a line, rows that share a category make one point when there is a
/// summary, and each row is a point of its own when there is none. A value that is not a number
/// leaves a gap (or is left out of a summary).
pub(crate) fn expand_series(
    result: &QueryResult,
    categories: usize,
    value: usize,
    groups: &[usize],
    filters: &[ResolvedFilter<'_>],
    summary: ChartSummaryV1,
) -> Vec<ChartLine> {
    struct Accumulating {
        key: Vec<String>,
        /// Each point: its category, the numbers that make it, and how many rows it has.
        points: Vec<(String, Vec<f64>, usize, bool)>,
    }
    let mut lines: Vec<Accumulating> = Vec::new();
    for row in &result.rows {
        if !row_passes(row, filters) {
            continue;
        }
        let Some(category) = row.values.get(categories).and_then(|cell| cell.text.as_deref()) else {
            continue;
        };
        let key: Vec<String> = groups
            .iter()
            .map(|index| {
                row.values
                    .get(*index)
                    .and_then(|cell| cell.text.as_deref())
                    .map_or_else(|| String::from(BLANK_GROUP), str::to_string)
            })
            .collect();
        let number = row
            .values
            .get(value)
            .and_then(|cell| cell.text.as_deref())
            .and_then(|text| text.trim().parse::<f64>().ok())
            .filter(|number| number.is_finite());
        let line = match lines.iter().position(|line| line.key == key) {
            Some(position) => &mut lines[position],
            None => {
                lines.push(Accumulating { key, points: Vec::new() });
                lines.last_mut().expect("just pushed")
            }
        };
        if summary == ChartSummaryV1::AsIs {
            line.points.push((category.to_string(), number.into_iter().collect(), 1, number.is_some()));
        } else if let Some(point) = line.points.iter_mut().find(|point| point.0 == category) {
            point.1.extend(number);
            point.2 += 1;
        } else {
            line.points.push((category.to_string(), number.into_iter().collect(), 1, number.is_some()));
        }
    }
    lines.sort_by(|a, b| {
        a.key
            .iter()
            .zip(&b.key)
            .map(|(x, y)| compare_group_values(x, y))
            .find(|ordering| ordering.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    lines
        .into_iter()
        .map(|line| ChartLine {
            group: line.key.join(" \u{b7} "),
            points: line
                .points
                .into_iter()
                .map(|(category, numbers, rows, _)| ChartPoint { category, value: combine(summary, &numbers, rows) })
                .collect(),
        })
        .collect()
}

/// How a series would come out of a result, for telling the user what to expect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DataCheck {
    /// How many rows the result has.
    pub(crate) rows: usize,
    /// How many of them pass the filters.
    pub(crate) rows_used: usize,
    /// How many lines the series draws.
    pub(crate) lines: usize,
    /// How many points the lines have in all.
    pub(crate) points: usize,
    /// How many values are not numbers (or are blank) and are left out.
    pub(crate) skipped: usize,
    /// Whether some line has a category in more than one row, which is drawn as separate points.
    pub(crate) repeated_categories: bool,
}

/// Works out what a series with these columns draws from a result.
pub(crate) fn check_series(
    result: &QueryResult,
    categories: usize,
    value: usize,
    groups: &[usize],
    filters: &[ResolvedFilter<'_>],
    summary: ChartSummaryV1,
) -> DataCheck {
    let lines = expand_series(result, categories, value, groups, filters, summary);
    let rows_used = result.rows.iter().filter(|row| row_passes(row, filters)).count();
    let mut check = DataCheck { rows: result.rows.len(), rows_used, lines: lines.len(), ..Default::default() };
    for line in &lines {
        check.points += line.points.len();
        let mut seen: Vec<&str> = Vec::new();
        for point in &line.points {
            if seen.contains(&point.category.as_str()) {
                check.repeated_categories = true;
            }
            seen.push(&point.category);
        }
    }
    if summary != ChartSummaryV1::Count {
        check.skipped = result
            .rows
            .iter()
            .filter(|row| row_passes(row, filters))
            .filter(|row| row.values.get(categories).is_some_and(|cell| cell.text.is_some()))
            .filter(|row| {
                !row.values
                    .get(value)
                    .and_then(|cell| cell.text.as_deref())
                    .is_some_and(|text| text.trim().parse::<f64>().is_ok_and(f64::is_finite))
            })
            .count();
    }
    check
}

/// Returns the name of a series as the user sees it in the list: the name they gave it, or the
/// name of its values column, followed by the columns it is grouped by.
pub(crate) fn series_title(series: &crate::state::ChartSeriesV1) -> String {
    if !series.name.trim().is_empty() {
        return series.name.trim().to_string();
    }
    let name_of = |source: &QueryColumnSourceV1| match source {
        QueryColumnSourceV1::Field { name, .. } => name.clone(),
        QueryColumnSourceV1::Expression { expression } => expression.clone(),
    };
    let value = series.column(ROLE_VALUES).map(name_of).unwrap_or_else(|| String::from("Series"));
    let groups: Vec<String> = series.columns(crate::state::ROLE_SPLIT_BY).iter().map(name_of).collect();
    if groups.is_empty() { value } else { format!("{value} by {}", groups.join(", ")) }
}

/// Returns the keys of the entries a series makes from a query result, in the order they are drawn:
/// the group values of each line, joined with " \u{b7} ", and one empty key for a series without a
/// group. A series that cannot be read from the result has none.
pub(crate) fn entry_keys(series: &crate::state::ChartSeriesV1, chart_type: crate::state::ChartTypeV1, result: &QueryResult) -> Vec<String> {
    if !series.is_complete(chart_type) {
        return Vec::new();
    }
    if chart_type.family() == crate::state::ChartFamilyV1::Round {
        return pie::slices_of(series, result).into_iter().map(|slice| slice.key).collect();
    }
    if chart_type == crate::state::ChartTypeV1::Scatter {
        return scatter::groups_of(series, result).into_iter().map(|group| group.key).collect();
    }
    let lookup = |role: &str| series.column(role).and_then(|source| column_index(result, source));
    let (Some(categories), Some(values)) = (lookup(ROLE_CATEGORIES), lookup(ROLE_VALUES)) else {
        return Vec::new();
    };
    let groups: Vec<usize> = series.columns(crate::state::ROLE_SPLIT_BY).iter().filter_map(|source| column_index(result, source)).collect();
    let filters = resolve_filters(result, &series.filters);
    let lines = limit_lines(expand_series(result, categories, values, &groups, &filters, series.summary), series.entry_limit, series.rank_by);
    lines.into_iter().map(|line| line.group).collect()
}

/// Returns the keys of every entry the query result has for a series, whatever its filters and limit
/// leave out. An entry the user left out on purpose is still in the data; only one that is not there
/// at all is gone.
pub(crate) fn entry_keys_in_data(series: &crate::state::ChartSeriesV1, chart_type: crate::state::ChartTypeV1, result: &QueryResult) -> Vec<String> {
    if !series.is_complete(chart_type) {
        return Vec::new();
    }
    if chart_type.family() == crate::state::ChartFamilyV1::Round {
        return pie::slices_in_data(series, result, &[]).0.into_iter().map(|slice| slice.key).collect();
    }
    if chart_type == crate::state::ChartTypeV1::Scatter {
        return scatter::groups_in_data(series, result, &[]).into_iter().map(|group| group.key).collect();
    }
    let lookup = |role: &str| series.column(role).and_then(|source| column_index(result, source));
    let (Some(categories), Some(values)) = (lookup(ROLE_CATEGORIES), lookup(ROLE_VALUES)) else {
        return Vec::new();
    };
    let groups: Vec<usize> = series.columns(crate::state::ROLE_SPLIT_BY).iter().filter_map(|source| column_index(result, source)).collect();
    expand_series(result, categories, values, &groups, &[], series.summary).into_iter().map(|line| line.group).collect()
}

/// Says what is wrong with a series that cannot be drawn, in words for the person editing the
/// chart, or `None` when it can be drawn. It is for the editor only: a page that is viewed, printed
/// or saved as a PDF says nothing of this, and shows its generic placeholder.
pub(crate) fn series_problem<'a>(
    series: &crate::state::ChartSeriesV1,
    chart_type: crate::state::ChartTypeV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> Option<String> {
    if !series.is_complete(chart_type) {
        return Some("Choose the query and the columns this series needs".to_string());
    }
    let Some(result) = result_of(&series.query_key()) else {
        return Some("Its query has no result yet: it may not have run, or it is not in this report".to_string());
    };
    let missing = |source: &QueryColumnSourceV1| match source {
        QueryColumnSourceV1::Field { name, .. } if column_index(result, source).is_none() => Some(format!("The column {name} is not in the query's result")),
        _ => None,
    };
    for role in [chart_type.category_role(), ROLE_VALUES] {
        if let Some(problem) = series.column(role).and_then(missing) {
            return Some(problem);
        }
    }
    if let Some(problem) = series.columns(crate::state::ROLE_SPLIT_BY).iter().find_map(|source| missing(source)) {
        return Some(problem);
    }
    // Rows can only be counted when the values are not numbers.
    if let Some(source) = series.column(ROLE_VALUES)
        && let Some(index) = column_index(result, source)
        && !summaries_for(result.columns[index].kind).contains(&series.summary)
    {
        let name = &result.columns[index].name;
        return Some(format!("The column {name} is not a number, so its rows can only be counted: choose Count to combine them"));
    }
    if entry_keys(series, chart_type, result).is_empty() {
        return Some(if series.filters.is_empty() { "Its query returned no rows".to_string() } else { "No rows pass its filters".to_string() });
    }
    None
}

/// Says why a chart has nothing to draw, for the editor: what is wrong with each series that is
/// shown, or that all of them are hidden. Empty when something can be drawn.
pub(crate) fn chart_problems<'a>(chart: &crate::state::ChartObjectV1, result_of: &dyn Fn(&str) -> Option<&'a QueryResult>) -> Vec<String> {
    let Some(chart_type) = chart.chart_type else { return Vec::new() };
    let shown: Vec<&crate::state::ChartSeriesV1> = chart.series.iter().filter(|series| !series.hidden).collect();
    if shown.is_empty() {
        return if chart.series.is_empty() { Vec::new() } else { vec!["Every series is hidden".to_string()] };
    }
    let problems: Vec<String> = shown
        .iter()
        .map(|series| series_problem(series, chart_type, result_of).map(|problem| format!("{}: {problem}", series_title(series))))
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default();
    problems
}

/// Returns the entries of a series to list, with whether the data has each: the ones its query
/// result makes now, then those with saved settings whose value is not in the data at all. A value
/// that is in the data but left out by a filter or by the limit is not listed: it was left out on
/// purpose.
pub(crate) fn listed_entries(
    series: &crate::state::ChartSeriesV1,
    chart_type: crate::state::ChartTypeV1,
    result: Option<&QueryResult>,
) -> Vec<(String, bool)> {
    let Some(result) = result else {
        // Without a result nothing is known to be missing, so what was saved is listed as it is.
        return series.entries.keys().map(|key| (key.clone(), true)).collect();
    };
    let mut keys: Vec<(String, bool)> = entry_keys(series, chart_type, result).into_iter().map(|key| (key, true)).collect();
    let in_data = entry_keys_in_data(series, chart_type, result);
    for key in series.entries.keys() {
        if !keys.iter().any(|(listed, _)| listed == key) && !in_data.contains(key) {
            keys.push((key.clone(), false));
        }
    }
    keys
}

/// Returns what an entry is called: its group values, or, for a series without a group, the
/// series' name.
pub(crate) fn entry_title(series: &crate::state::ChartSeriesV1, key: &str) -> String {
    if key.is_empty() { series_title(series) } else { key.to_string() }
}

/// Returns the name of one line of a series: the group it is for, or, with no group, the name of
/// the series. When the chart has several series, a grouped line also starts with the series' name
/// so lines of different series can be told apart.
pub(crate) fn line_name(series: &crate::state::ChartSeriesV1, group: &str, several_series: bool) -> String {
    if group.is_empty() {
        return series_title(series);
    }
    let name = series.name.trim();
    if several_series {
        let base = if name.is_empty() { series_title_values(series) } else { name.to_string() };
        format!("{base} \u{b7} {group}")
    } else {
        group.to_string()
    }
}

/// The name of a series' values column alone.
fn series_title_values(series: &crate::state::ChartSeriesV1) -> String {
    match series.column(ROLE_VALUES) {
        Some(QueryColumnSourceV1::Field { name, .. }) => name.clone(),
        Some(QueryColumnSourceV1::Expression { expression }) => expression.clone(),
        None => String::from("Series"),
    }
}

/// Returns what writes the values of one column of a result as text: the format the series chose
/// for it, or, when it chose none, the way the application shows a column of that type.
pub(crate) fn column_formatter(
    result: &QueryResult,
    column: usize,
    format: Option<&crate::formatting::ColumnDataFormatV1>,
) -> crate::formatting::ColumnFormatter {
    let kind = result.columns.get(column).map_or(DataKind::Unknown, |column| column.kind);
    let samples = result.rows.iter().take(200).filter_map(|row| row.values.get(column).and_then(|cell| cell.text.as_deref()));
    crate::formatting::ColumnFormatter::resolve(&crate::formatting::app_formats(), format, kind, samples)
}

/// Builds what a line chart draws from its series, reading each series' query through `result_of`
/// (which finds a query's result by the key a series saves it under).
///
/// A series whose query has no result, or that lacks a column it needs, adds nothing; the others
/// still draw. Each line is a series of the library's chart, in the order of the chart's series and,
/// within a series, of its groups. The x axis has a slot for each category in the order they first
/// appear across all the lines, and a category that appears more than once in a line takes one slot
/// for each time, so lines of different queries meet on the same categories. A line has a gap
/// where it has no value. Returns `None` when nothing is left to draw.
pub(crate) fn axis_input<'a>(
    chart: &crate::state::ChartObjectV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> Option<AxisChartInput> {
    axis_input_with_entries(chart, result_of).map(|(input, _)| input)
}

/// Returns the colour each entry is drawn in now, by series id and entry key, including the ones
/// that take a free colour because they were given none.
pub(crate) fn entry_colors<'a>(
    chart: &crate::state::ChartObjectV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> std::collections::HashMap<(String, String), String> {
    use crate::chart_render::ChartInput;
    let Some((input, entries)) = chart_input_with_entries(chart, result_of) else {
        return std::collections::HashMap::new();
    };
    let colors: Vec<Option<String>> = match input {
        ChartInput::Axis(line) => line.series.into_iter().map(|line| line.color).collect(),
        ChartInput::Pie(pie) => pie.slices.into_iter().map(|slice| slice.color).collect(),
        ChartInput::Gauge(gauge) => gauge.dials.into_iter().map(|dial| dial.color).collect(),
        ChartInput::Scatter(scatter) => scatter.sets.into_iter().map(|set| set.color).collect(),
        // The cells are coloured by their values, not by entries.
        ChartInput::Heatmap(_) => Vec::new(),
    };
    entries.into_iter().zip(colors).filter_map(|(entry, color)| color.map(|color| (entry, color))).collect()
}

/// Builds what a chart is drawn from, whatever its type, reading each series' query through
/// `result_of`. `None` when there is nothing to draw.
pub(crate) fn chart_input<'a>(chart: &crate::state::ChartObjectV1, result_of: &dyn Fn(&str) -> Option<&'a QueryResult>) -> Option<crate::chart_render::ChartInput> {
    chart_input_with_entries(chart, result_of).map(|(input, _)| input)
}

/// Builds the input like [`chart_input`], with the series id and entry key of each line or slice, in
/// order.
fn chart_input_with_entries<'a>(
    chart: &crate::state::ChartObjectV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> Option<(crate::chart_render::ChartInput, Vec<(String, String)>)> {
    match chart.chart_type? {
        crate::state::ChartTypeV1::Waterfall => return waterfall::waterfall_input_with_entries(chart, result_of),
        crate::state::ChartTypeV1::Scatter => return scatter::scatter_input_with_entries(chart, result_of),
        crate::state::ChartTypeV1::Histogram => return histogram::histogram_input_with_entries(chart, result_of),
        crate::state::ChartTypeV1::Heatmap => return heatmap::heatmap_input_with_entries(chart, result_of),
        _ => {}
    }
    match chart.chart_type?.family() {
        crate::state::ChartFamilyV1::Axis => {
            axis_input_with_entries(chart, result_of).map(|(input, entries)| (crate::chart_render::ChartInput::Axis(input), entries))
        }
        crate::state::ChartFamilyV1::Round => pie::pie_input_with_entries(chart, result_of),
        crate::state::ChartFamilyV1::Dial => gauge::gauge_input_with_entries(chart, result_of),
    }
}

/// Builds the input like [`axis_input`], with the series id and entry key of each line, in order.
fn axis_input_with_entries<'a>(
    chart: &crate::state::ChartObjectV1,
    result_of: &dyn Fn(&str) -> Option<&'a QueryResult>,
) -> Option<(AxisChartInput, Vec<(String, String)>)> {
    let chart_type = chart.chart_type?;
    // The lines of every series that can be drawn, with the series they belong to.
    let mut drawn: Vec<(&crate::state::ChartSeriesV1, Vec<ChartLine>)> = Vec::new();
    // How the categories are written: the first series that can be drawn decides, since the axis is
    // shared by all of them.
    let mut label_formatter: Option<crate::formatting::ColumnFormatter> = None;
    // What kind the categories are, which decides how they are put in order.
    let mut category_kind = DataKind::Unknown;
    for series in &chart.series {
        if series.hidden || !series.is_complete(chart_type) {
            continue;
        }
        let Some(result) = result_of(&series.query_key()) else {
            continue;
        };
        let lookup = |role: &str| series.column(role).and_then(|source| column_index(result, source));
        let (Some(categories), Some(values)) = (lookup(ROLE_CATEGORIES), lookup(ROLE_VALUES)) else {
            continue;
        };
        let groups: Vec<usize> =
            series.columns(crate::state::ROLE_SPLIT_BY).iter().filter_map(|source| column_index(result, source)).collect();
        let filters = resolve_filters(result, &series.filters);
        let lines = limit_lines(expand_series(result, categories, values, &groups, &filters, series.summary), series.entry_limit, series.rank_by);
        if !lines.is_empty() {
            if label_formatter.is_none() {
                category_kind = result.columns.get(categories).map_or(DataKind::Unknown, |column| column.kind);
                label_formatter = Some(column_formatter(result, categories, series.formats.get(ROLE_CATEGORIES)));
            }
            drawn.push((series, lines));
        }
    }
    if drawn.is_empty() {
        return None;
    }
    let several = drawn.len() > 1;
    // Two value axes only when lines of both sides are drawn; on one side there is one axis, and the
    // library is not asked for an empty one.
    let two_y_axes = !matches!(chart_type, crate::state::ChartTypeV1::HorizontalBar | crate::state::ChartTypeV1::Radar | crate::state::ChartTypeV1::Waterfall | crate::state::ChartTypeV1::Scatter)
        && drawn.iter().any(|(series, _)| series.y_axis == crate::state::ChartYAxisV1::Left)
        && drawn.iter().any(|(series, _)| series.y_axis == crate::state::ChartYAxisV1::Right);

    // A slot on the x axis for each category, and for each repeat of it within a line.
    let mut slots: Vec<(String, usize)> = Vec::new();
    let mut slot_of: std::collections::HashMap<(String, usize), usize> = std::collections::HashMap::new();
    for (series, lines) in &drawn {
        for line in lines {
            // A hidden entry does not draw, so it does not make room on the x axis either.
            if series.entries.get(&line.group).is_some_and(|entry| entry.hidden) {
                continue;
            }
            let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
            for point in &line.points {
                let times = seen.entry(point.category.as_str()).or_insert(0);
                let key = (point.category.clone(), *times);
                *times += 1;
                if !slot_of.contains_key(&key) {
                    slot_of.insert(key.clone(), slots.len());
                    slots.push(key);
                }
            }
        }
    }

    // The order of the categories, when the user chose one. A category that repeats within a line
    // keeps its repeats in the order they came.
    match chart.style.get(crate::chart_style::ID_X_SORT).and_then(serde_json::Value::as_str) {
        Some(direction @ ("asc" | "desc")) => {
            let descending = direction == "desc";
            slots.sort_by(|(a, repeat_a), (b, repeat_b)| {
                let order = compare_categories(category_kind, a, b);
                (if descending { order.reverse() } else { order }).then(repeat_a.cmp(repeat_b))
            });
            slot_of = slots.iter().enumerate().map(|(position, slot)| (slot.clone(), position)).collect();
        }
        _ => {}
    }

    // Colours: an entry's own colour is its colour. A series' own colour, from before entries had
    // theirs, goes to its first line when that has none. The other lines take the palette colours
    // that nothing uses, in order. The colours of entries that are not in today's data count as
    // used, so a value that returns finds its colour free.
    let mut colors = ColorPool::new(
        drawn.iter().flat_map(|(series, _)| series.color.iter().cloned().chain(series.entries.values().filter_map(|entry| entry.color.clone()))),
    );

    let mut series_out = Vec::new();
    let mut entry_of_line = Vec::new();
    for (series, lines) in &drawn {
        for (position, line) in lines.iter().enumerate() {
            let mut values = vec![None; slots.len()];
            let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
            for point in &line.points {
                let times = seen.entry(point.category.as_str()).or_insert(0);
                if let Some(slot) = slot_of.get(&(point.category.clone(), *times)) {
                    values[*slot] = point.value;
                }
                *times += 1;
            }
            let entry = series.entries.get(&line.group);
            let color = match (entry.and_then(|entry| entry.color.as_ref()), position, &series.color) {
                (Some(color), _, _) => color.clone(),
                (None, 0, Some(color)) => color.clone(),
                _ => colors.spare(),
            };
            // The chart's default for series, then the series' own, then the entry's.
            let style = crate::chart_style::series_style_over(&chart.series_style, &series.style);
            let style = match entry {
                Some(entry) => crate::chart_style::series_style_over(&style, &entry.style),
                None => style,
            };
            // The colour is settled above even for a hidden entry, so hiding one moves no other.
            if entry.is_some_and(|entry| entry.hidden) {
                continue;
            }
            entry_of_line.push((series.id.clone(), line.group.clone()));
            let name = match entry.map(|entry| entry.name.trim()).filter(|name| !name.is_empty()) {
                Some(name) => name.to_string(),
                None => line_name(series, &line.group, several),
            };
            series_out.push(ChartSeries {
                name,
                values,
                color: Some(color),
                style: crate::chart_style::apply_series(chart_type, &style),
                y_axis_index: usize::from(two_y_axes && series.y_axis == crate::state::ChartYAxisV1::Right),
            });
        }
    }
    if series_out.is_empty() {
        return None;
    }
    if legend_lists_entries_once(chart) {
        // The library leaves out the legend entry of a line with no text; the line is still drawn.
        let entries: Vec<(String, Option<String>)> = series_out.iter().map(|line| (line.name.clone(), line.color.clone())).collect();
        for index in repeated_legend_entries(&entries, false) {
            series_out[index].name.clear();
        }
    }
    let mut categories: Vec<String> = slots
        .into_iter()
        .map(|(category, _)| match &label_formatter {
            Some(formatter) => formatter.text(Some(&category)).into_owned(),
            None => category,
        })
        .collect();
    // The library draws the first category of horizontal bars at the bottom, so a list would read from
    // the bottom up; the first is put at the top, as a list is read.
    if chart_type == crate::state::ChartTypeV1::HorizontalBar {
        categories.reverse();
        series_out.iter_mut().for_each(|line| line.values.reverse());
    }
    Some((AxisChartInput {
        kind: axis_kind(chart_type),
        stacking: stacking_of(chart),
        totals: Vec::new(),
        categories,
        series: series_out,
        title: String::new(),
        x_prefix: chart.style_text(crate::state::STYLE_X_PREFIX),
        x_suffix: chart.style_text(crate::state::STYLE_X_SUFFIX),
        y_prefix: chart.style_text(crate::state::STYLE_Y_PREFIX),
        y_suffix: chart.style_text(crate::state::STYLE_Y_SUFFIX),
        two_y_axes,
        y2_prefix: chart.style_text(&crate::chart_style::right_id(crate::chart_style::ID_Y_PREFIX)),
        y2_suffix: chart.style_text(&crate::chart_style::right_id(crate::chart_style::ID_Y_SUFFIX)),
        style: crate::chart_style::apply(chart_type, &chart.style),
        background: chart.background_color.clone(),
    }, entry_of_line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ResultCell, ResultColumn, ResultRow};

    fn column(name: &str, kind: DataKind) -> ResultColumn {
        ResultColumn { name: name.to_string(), source: Some(format!("t.{name}")), kind }
    }

    fn result(columns: Vec<ResultColumn>, rows: &[&[Option<&str>]]) -> QueryResult {
        QueryResult {
            columns,
            rows: rows
                .iter()
                .map(|row| ResultRow {
                    values: row.iter().map(|cell| cell.map_or_else(ResultCell::null, |text| ResultCell::value(text.to_string()))).collect(),
                })
                .collect(),
            row_count: rows.len(),
        }
    }

    fn sales() -> QueryResult {
        result(
            vec![column("Month", DataKind::Text), column("Region", DataKind::Text), column("Sales", DataKind::Number)],
            &[
                &[Some("Jan"), Some("North"), Some("10")],
                &[Some("Jan"), Some("South"), Some("20")],
                &[Some("Feb"), Some("North"), Some("15")],
                &[Some("Feb"), Some("South"), None],
                &[None, Some("South"), Some("7")],
                &[Some("Mar"), Some("North"), Some("x")],
            ],
        )
    }

    #[test]
    fn a_saved_column_is_found_by_its_source_then_by_its_name() {
        let result = sales();
        let by_source = QueryColumnSourceV1::Field { source_id: Some("t.Sales".to_string()), name: "Old name".to_string() };
        let by_name = QueryColumnSourceV1::Field { source_id: None, name: "Region".to_string() };
        let missing = QueryColumnSourceV1::Field { source_id: None, name: "Gone".to_string() };
        assert_eq!(column_index(&result, &by_source), Some(2));
        assert_eq!(column_index(&result, &by_name), Some(1));
        assert_eq!(column_index(&result, &missing), None);
        assert_eq!(column_index(&result, &QueryColumnSourceV1::Expression { expression: "1+1".to_string() }), None);
        assert_eq!(column_source(&result, 2), Some(QueryColumnSourceV1::Field { source_id: Some("t.Sales".to_string()), name: "Sales".to_string() }));
        assert_eq!(column_source(&result, 9), None);
    }

    #[test]
    fn numeric_roles_take_numbers_and_unknown_kinds_but_not_text() {
        let result = result(
            vec![column("A", DataKind::Text), column("B", DataKind::Number), column("C", DataKind::Unknown), column("D", DataKind::Date)],
            &[],
        );
        assert_eq!(columns_for_role(&result, RoleColumnV1::Any), [0, 1, 2, 3]);
        assert_eq!(columns_for_role(&result, RoleColumnV1::Numeric), [1, 2]);
    }

    #[test]
    fn a_new_series_starts_with_the_first_label_column_and_the_first_number() {
        assert_eq!(default_columns(&sales(), ChartTypeV1::Line), [(ROLE_CATEGORIES, 0), (ROLE_VALUES, 2)]);
        // Only numbers: the first is the label and the next is the value.
        let numbers = result(vec![column("Year", DataKind::Number), column("Total", DataKind::Number)], &[]);
        assert_eq!(default_columns(&numbers, ChartTypeV1::Line), [(ROLE_CATEGORIES, 0), (ROLE_VALUES, 1)]);
        // Nothing numeric to chart: only the labels are offered.
        let text = result(vec![column("Name", DataKind::Text)], &[]);
        assert_eq!(default_columns(&text, ChartTypeV1::Line), [(ROLE_CATEGORIES, 0)]);
        assert!(default_columns(&result(vec![], &[]), ChartTypeV1::Line).is_empty());
    }

    #[test]
    fn pie_charts_ask_for_labels_not_categories() {
        assert_eq!(default_columns(&sales(), ChartTypeV1::Pie), [(ROLE_LABELS, 0), (ROLE_VALUES, 2)]);
    }

    #[test]
    fn an_ungrouped_series_is_one_line_in_row_order() {
        let lines = expand_series(&sales(), 0, 2, &[], &[], ChartSummaryV1::AsIs);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].group, "");
        let points: Vec<(&str, Option<f64>)> = lines[0].points.iter().map(|point| (point.category.as_str(), point.value)).collect();
        assert_eq!(points, [("Jan", Some(10.0)), ("Jan", Some(20.0)), ("Feb", Some(15.0)), ("Feb", None), ("Mar", None)]);
    }

    #[test]
    fn a_summary_makes_one_point_for_each_category() {
        let line = &expand_series(&sales(), 0, 2, &[], &[], ChartSummaryV1::Sum)[0];
        let points: Vec<(&str, Option<f64>)> = line.points.iter().map(|point| (point.category.as_str(), point.value)).collect();
        assert_eq!(points, [("Jan", Some(30.0)), ("Feb", Some(15.0)), ("Mar", None)], "Mar has no number to add");
        let average = &expand_series(&sales(), 0, 2, &[], &[], ChartSummaryV1::Average)[0];
        assert_eq!(average.points[0].value, Some(15.0));
        let count = &expand_series(&sales(), 0, 2, &[], &[], ChartSummaryV1::Count)[0];
        assert_eq!(count.points.iter().map(|point| point.value).collect::<Vec<_>>(), [Some(2.0), Some(2.0), Some(1.0)]);
        let min = &expand_series(&sales(), 0, 2, &[], &[], ChartSummaryV1::Min)[0];
        let max = &expand_series(&sales(), 0, 2, &[], &[], ChartSummaryV1::Max)[0];
        assert_eq!((min.points[0].value, max.points[0].value), (Some(10.0), Some(20.0)));
    }

    #[test]
    fn a_group_column_makes_a_line_for_each_value_found() {
        let lines = expand_series(&sales(), 0, 2, &[1], &[], ChartSummaryV1::AsIs);
        let names: Vec<&str> = lines.iter().map(|line| line.group.as_str()).collect();
        assert_eq!(names, ["North", "South"], "sorted by the group");
        assert_eq!(lines[0].points.iter().map(|point| point.category.as_str()).collect::<Vec<_>>(), ["Jan", "Feb", "Mar"]);
        assert_eq!(lines[1].points.iter().map(|point| point.value).collect::<Vec<_>>(), [Some(20.0), None]);
    }

    #[test]
    fn several_group_columns_make_a_line_for_each_combination_in_the_order_listed() {
        let data = result(
            vec![column("Month", DataKind::Text), column("Division", DataKind::Text), column("Site", DataKind::Text), column("Sales", DataKind::Number)],
            &[
                &[Some("Jan"), Some("South"), Some("B"), Some("1")],
                &[Some("Jan"), Some("North"), Some("B"), Some("2")],
                &[Some("Jan"), Some("North"), Some("A"), Some("3")],
                &[Some("Jan"), Some("South"), Some("A"), Some("4")],
            ],
        );
        let names = |groups: &[usize]| {
            expand_series(&data, 0, 3, groups, &[], ChartSummaryV1::Sum).into_iter().map(|line| line.group).collect::<Vec<_>>()
        };
        assert_eq!(names(&[1, 2]), ["North \u{b7} A", "North \u{b7} B", "South \u{b7} A", "South \u{b7} B"]);
        assert_eq!(names(&[2, 1]), ["A \u{b7} North", "A \u{b7} South", "B \u{b7} North", "B \u{b7} South"], "the order of the columns decides the order");
    }

    #[test]
    fn group_values_that_are_numbers_sort_as_numbers_and_blanks_are_named() {
        let data = result(
            vec![column("Month", DataKind::Text), column("Year", DataKind::Number), column("Sales", DataKind::Number)],
            &[&[Some("Jan"), Some("10"), Some("1")], &[Some("Jan"), Some("9"), Some("1")], &[Some("Jan"), None, Some("1")]],
        );
        let names: Vec<String> = expand_series(&data, 0, 2, &[1], &[], ChartSummaryV1::Sum).into_iter().map(|line| line.group).collect();
        assert_eq!(names, ["9", "10", "(blank)"].map(String::from), "9 before 10, and the blank last");
    }

    #[test]
    fn the_check_counts_lines_and_points_and_tells_what_is_left_out() {
        let result = sales();
        let as_is = check_series(&result, 0, 2, &[], &[], ChartSummaryV1::AsIs);
        assert_eq!(as_is, DataCheck { rows: 6, rows_used: 6, lines: 1, points: 5, skipped: 2, repeated_categories: true });
        let summed = check_series(&result, 0, 2, &[], &[], ChartSummaryV1::Sum);
        assert_eq!((summed.points, summed.repeated_categories), (3, false), "Jan, Feb and Mar");
        assert_eq!(check_series(&result, 0, 2, &[], &[], ChartSummaryV1::Count).skipped, 0, "counting rows needs no numbers");
        let grouped = check_series(&result, 0, 2, &[1], &[], ChartSummaryV1::AsIs);
        assert_eq!((grouped.lines, grouped.repeated_categories), (2, false), "each region has each month once");
    }

    #[test]
    fn a_series_is_titled_by_its_name_then_its_data() {
        use crate::state::{ChartSeriesV1, ROLE_SPLIT_BY};
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut series = ChartSeriesV1 { id: "s".to_string(), ..Default::default() };
        assert_eq!(series_title(&series), "Series");
        series.set_column(ROLE_VALUES, Some(field("Sales")));
        assert_eq!(series_title(&series), "Sales");
        series.set_columns(ROLE_SPLIT_BY, vec![field("Division"), field("Site")]);
        assert_eq!(series_title(&series), "Sales by Division, Site");
        series.name = "  Revenue ".to_string();
        assert_eq!(series_title(&series), "Revenue");
    }

    #[test]
    fn a_line_is_named_after_its_group_and_after_the_series_when_there_are_several() {
        use crate::state::{ChartSeriesV1, ROLE_SPLIT_BY};
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut series = ChartSeriesV1 { id: "s".to_string(), ..Default::default() };
        series.set_column(ROLE_VALUES, Some(field("Sales")));
        assert_eq!(line_name(&series, "", false), "Sales", "no group: named after the values");
        series.set_columns(ROLE_SPLIT_BY, vec![field("Region")]);
        assert_eq!(line_name(&series, "North", false), "North");
        assert_eq!(line_name(&series, "North", true), "Sales \u{b7} North");
        series.name = "Revenue".to_string();
        assert_eq!(line_name(&series, "North", true), "Revenue \u{b7} North");
        assert_eq!(line_name(&series, "", true), "Revenue");
    }

    fn chart_with(series: Vec<crate::state::ChartSeriesV1>) -> crate::state::ChartObjectV1 {
        let mut chart = crate::state::ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Line));
        chart.series = series;
        chart
    }

    const QUERY_A: &str = "6f9619ff-8b86-d011-b42d-00cf4fc964ff";
    const QUERY_B: &str = "7a9619ff-8b86-d011-b42d-00cf4fc964ff";

    fn series_of_query(id: &str, query: &str, categories: &str, values: &str, groups: &[&str], color: Option<&str>) -> crate::state::ChartSeriesV1 {
        use crate::state::ROLE_SPLIT_BY;
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut series = crate::state::ChartSeriesV1 { id: id.to_string(), query_id: query.to_string(), color: color.map(String::from), ..Default::default() };
        series.set_column(ROLE_CATEGORIES, Some(field(categories)));
        series.set_column(ROLE_VALUES, Some(field(values)));
        series.set_columns(ROLE_SPLIT_BY, groups.iter().map(|name| field(name)).collect());
        series
    }

    #[test]
    fn a_series_becomes_a_line_with_its_colour_and_the_name_of_its_values() {
        let data = sales();
        let chart = chart_with(vec![series_of_query("a", QUERY_A, "Month", "Sales", &[], Some("#4c78a8"))]);
        let input = axis_input(&chart, &|key| (key == QUERY_A).then_some(&data)).expect("there is a line");
        assert_eq!(input.series.len(), 1);
        assert_eq!((input.series[0].name.as_str(), input.series[0].color.as_deref()), ("Sales", Some("#4c78a8")));
        // The rows of a month repeat, so each repeat has a slot of its own.
        assert_eq!(input.categories, ["Jan", "Jan", "Feb", "Feb", "Mar"]);
        assert_eq!(input.series[0].values, [Some(10.0), Some(20.0), Some(15.0), None, None]);
    }

    #[test]
    fn a_grouped_series_is_a_line_for_each_group_named_after_it() {
        let data = sales();
        let chart = chart_with(vec![series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], Some("#4c78a8"))]);
        let input = axis_input(&chart, &|_| Some(&data)).unwrap();
        let names: Vec<&str> = input.series.iter().map(|line| line.name.as_str()).collect();
        assert_eq!(names, ["North", "South"]);
        assert_eq!(input.categories, ["Jan", "Feb", "Mar"]);
        assert_eq!(input.series[0].values, [Some(10.0), Some(15.0), None]);
        assert_eq!(input.series[1].values, [Some(20.0), None, None]);
        // The series' colour is the first line's; the second takes a palette colour no series uses.
        assert_eq!(input.series[0].color.as_deref(), Some("#4c78a8"));
        assert_ne!(input.series[1].color.as_deref(), Some("#4c78a8"));
        assert!(input.series[1].color.is_some());
    }

    #[test]
    fn series_from_different_queries_meet_on_the_same_categories() {
        let a = result(
            vec![column("Month", DataKind::Text), column("Sales", DataKind::Number)],
            &[&[Some("Jan"), Some("1")], &[Some("Feb"), Some("2")]],
        );
        let b = result(
            vec![column("M", DataKind::Text), column("Costs", DataKind::Number)],
            &[&[Some("Feb"), Some("5")], &[Some("Mar"), Some("6")]],
        );
        let chart = chart_with(vec![
            series_of_query("a", QUERY_A, "Month", "Sales", &[], Some("#4c78a8")),
            series_of_query("b", QUERY_B, "M", "Costs", &[], Some("#f58518")),
        ]);
        let input = axis_input(&chart, &|key| match key {
            QUERY_A => Some(&a),
            QUERY_B => Some(&b),
            _ => None,
        })
        .unwrap();
        assert_eq!(input.categories, ["Jan", "Feb", "Mar"]);
        assert_eq!(input.series[0].values, [Some(1.0), Some(2.0), None]);
        assert_eq!(input.series[1].values, [None, Some(5.0), Some(6.0)]);
        assert_eq!(input.series.iter().map(|line| line.name.as_str()).collect::<Vec<_>>(), ["Sales", "Costs"]);
    }

    #[test]
    fn a_hidden_series_is_left_out_and_a_chart_of_only_hidden_series_has_no_input() {
        let data = sales();
        let mut chart = chart_with(vec![
            series_of_query("a", QUERY_A, "Month", "Sales", &[], None),
            series_of_query("b", QUERY_A, "Month", "Sales", &["Region"], None),
        ]);
        chart.series[1].hidden = true;
        let input = axis_input(&chart, &|_| Some(&data)).unwrap();
        assert_eq!(input.series.len(), 1, "only the shown series is drawn");
        chart.series[0].hidden = true;
        assert!(axis_input(&chart, &|_| Some(&data)).is_none());
        chart.series[0].hidden = false;
        chart.series[1].hidden = false;
        assert!(axis_input(&chart, &|_| Some(&data)).unwrap().series.len() > 1, "showing it again brings it back");
    }

    #[test]
    fn an_entry_is_coloured_and_styled_by_its_group_value_over_its_series_and_the_chart() {
        use crate::state::ChartEntryV1;
        let data = sales();
        let mut chart = chart_with(vec![series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None)]);
        // The chart makes lines smooth, the series makes them not, and the entry makes one smooth again.
        chart.series_style.insert("series.smooth".to_string(), serde_json::json!(true));
        chart.series[0].style.insert("series.smooth".to_string(), serde_json::json!(false));
        chart.series[0].entries.insert(
            "South".to_string(),
            ChartEntryV1 { color: Some("#112233".to_string()), style: [("series.smooth".to_string(), serde_json::json!(true))].into(), ..Default::default() },
        );
        let lines = axis_input(&chart, &|_| Some(&data)).unwrap().series;
        let south = lines.iter().find(|line| line.name == "South").unwrap();
        let north = lines.iter().find(|line| line.name == "North").unwrap();
        assert_eq!(south.color.as_deref(), Some("#112233"));
        assert_ne!(north.color.as_deref(), Some("#112233"), "an entry without a colour takes a free one");
        assert_eq!(south.style.get("smooth"), Some(&serde_json::json!(true)), "the entry's own style wins over the series'");
        assert_ne!(north.style.get("smooth"), Some(&serde_json::json!(true)), "the series' wins over the chart's");
    }

    #[test]
    fn a_new_series_starts_with_the_first_date_for_its_categories_and_the_first_number_for_its_values() {
        let data = result(
            vec![column("Region", DataKind::Text), column("Day", DataKind::Date), column("Units", DataKind::Number), column("Sales", DataKind::Number)],
            &[],
        );
        let chosen = default_columns(&data, crate::state::ChartTypeV1::Line);
        assert_eq!(chosen, [(ROLE_CATEGORIES, 1), (ROLE_VALUES, 2)]);
        // With no date or time column, the first column that is not a number is used.
        let plain = result(vec![column("Units", DataKind::Number), column("Region", DataKind::Text), column("Sales", DataKind::Number)], &[]);
        assert_eq!(default_columns(&plain, crate::state::ChartTypeV1::Line), [(ROLE_CATEGORIES, 1), (ROLE_VALUES, 0)]);
        // A time of day counts as a moment as well.
        let times = result(vec![column("Region", DataKind::Text), column("At", DataKind::DateTime), column("Sales", DataKind::Number)], &[]);
        assert_eq!(default_columns(&times, crate::state::ChartTypeV1::Line)[0], (ROLE_CATEGORIES, 1));
    }

    #[test]
    fn categories_are_compared_by_value_for_numbers_and_moments_and_as_written_for_text() {
        use std::cmp::Ordering::{Equal, Greater, Less};
        // Numbers go by value, so 9 comes before 10, and what is not a number comes last.
        assert_eq!(compare_categories(DataKind::Number, "9", "10"), Less);
        assert_eq!(compare_categories(DataKind::Number, "x", "10"), Greater);
        assert_eq!(compare_categories(DataKind::Number, "x", "y"), Equal);
        // Text goes by its characters: "10" is before "9", and case does not matter.
        assert_eq!(compare_categories(DataKind::Text, "10", "9"), Less);
        assert_eq!(compare_categories(DataKind::Text, "apple", "Banana"), Less);
        assert_eq!(compare_categories(DataKind::Unknown, "b", "A"), Greater);
        // Dates and times go by when they are.
        assert_eq!(compare_categories(DataKind::Date, "2024-02-10", "2024-10-02"), Less);
        assert_eq!(compare_categories(DataKind::DateTime, "2024-03-05 14:30:00", "2024-03-05 09:00:00"), Greater);
        assert_eq!(compare_categories(DataKind::Time, "09:15", "14:30"), Less);
        assert_eq!(compare_categories(DataKind::Date, "not a date", "2024-01-01"), Greater);
    }

    #[test]
    fn the_x_axis_can_be_put_in_order_and_each_line_follows_it() {
        let data = result(
            vec![column("Day", DataKind::Number), column("Region", DataKind::Text), column("Sales", DataKind::Number)],
            &[&[Some("10"), Some("North"), Some("1")], &[Some("9"), Some("North"), Some("2")], &[Some("100"), Some("North"), Some("3")]],
        );
        let mut chart = chart_with(vec![series_of_query("a", QUERY_A, "Day", "Sales", &[], None)]);
        let draw = |chart: &crate::state::ChartObjectV1| axis_input(chart, &|_| Some(&data)).unwrap();
        let as_is = draw(&chart);
        assert_eq!(as_is.categories, ["10", "9", "100"]);
        assert_eq!(as_is.series[0].values, [Some(1.0), Some(2.0), Some(3.0)]);
        chart.style.insert(crate::chart_style::ID_X_SORT.to_string(), serde_json::json!("asc"));
        let up = draw(&chart);
        assert_eq!(up.categories, ["9", "10", "100"]);
        assert_eq!(up.series[0].values, [Some(2.0), Some(1.0), Some(3.0)], "the values move with their categories");
        chart.style.insert(crate::chart_style::ID_X_SORT.to_string(), serde_json::json!("desc"));
        assert_eq!(draw(&chart).categories, ["100", "10", "9"]);
        // A text column goes by its text, so 10 comes before 9.
        let text = result(
            vec![column("Day", DataKind::Text), column("Sales", DataKind::Number)],
            &[&[Some("9"), Some("1")], &[Some("10"), Some("2")]],
        );
        chart.style.insert(crate::chart_style::ID_X_SORT.to_string(), serde_json::json!("asc"));
        let chart = { let mut c = chart; c.series = vec![series_of_query("a", QUERY_A, "Day", "Sales", &[], None)]; c };
        assert_eq!(axis_input(&chart, &|_| Some(&text)).unwrap().categories, ["10", "9"]);
    }

    #[test]
    fn a_hidden_entry_is_not_drawn_and_moves_no_colour() {
        use crate::state::ChartEntryV1;
        let data = sales();
        let mut chart = chart_with(vec![series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None)]);
        let before = axis_input(&chart, &|_| Some(&data)).unwrap();
        let south_before = before.series.iter().find(|line| line.name == "South").unwrap().color.clone();
        chart.series[0].entries.insert("North".to_string(), ChartEntryV1 { hidden: true, ..Default::default() });
        let after = axis_input(&chart, &|_| Some(&data)).unwrap();
        assert_eq!(after.series.iter().map(|line| line.name.as_str()).collect::<Vec<_>>(), ["South"]);
        assert_eq!(after.series[0].color, south_before, "hiding North does not give South another colour");
        // With every entry hidden there is nothing to draw.
        chart.series[0].entries.insert("South".to_string(), ChartEntryV1 { hidden: true, ..Default::default() });
        assert!(axis_input(&chart, &|_| Some(&data)).is_none());
        // The editor asks for colours with nothing hidden, so a hidden entry still has its colour.
        let mut shown = chart.clone();
        for series in &mut shown.series {
            for entry in series.entries.values_mut() {
                entry.hidden = false;
            }
        }
        assert_eq!(entry_colors(&shown, &|_| Some(&data)).len(), 2);
    }

    #[test]
    fn only_the_best_lines_are_kept_by_the_way_they_are_ranked_and_in_their_own_order() {
        use crate::state::ChartRankV1 as Rank;
        let line = |group: &str, values: &[Option<f64>]| ChartLine {
            group: group.to_string(),
            points: values.iter().enumerate().map(|(index, value)| ChartPoint { category: index.to_string(), value: *value }).collect(),
        };
        let lines = vec![
            line("steady", &[Some(50.0), Some(50.0), Some(50.0), Some(50.0)]),
            line("jumps", &[Some(1.0), Some(1.0), Some(1.0), Some(90.0)]),
            line("fades", &[Some(80.0), Some(20.0), Some(5.0), Some(1.0)]),
            line("empty", &[None, None, None, None]),
        ];
        let kept = |limit: usize, rank: Rank| limit_lines(lines.clone(), limit, rank).into_iter().map(|line| line.group).collect::<Vec<_>>();
        // The one that stays low and then jumps is in by its highest value, and the lines keep their order.
        assert_eq!(kept(2, Rank::Highest), ["jumps", "fades"]);
        assert_eq!(kept(2, Rank::Total), ["steady", "fades"]);
        assert_eq!(kept(2, Rank::Latest), ["steady", "jumps"]);
        // Zero, or a limit that is not exceeded, keeps everything; a line with no values is last.
        assert_eq!(kept(0, Rank::Highest).len(), 4);
        assert_eq!(kept(4, Rank::Highest).len(), 4);
        assert_eq!(kept(3, Rank::Total), ["steady", "jumps", "fades"]);
        // Lines that rank the same keep the earlier ones.
        let tied = vec![line("a", &[Some(1.0)]), line("b", &[Some(1.0)]), line("c", &[Some(1.0)])];
        assert_eq!(limit_lines(tied, 2, Rank::Highest).into_iter().map(|line| line.group).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn a_series_with_a_limit_draws_and_lists_only_its_best_entries_but_knows_all_that_are_in_the_data() {
        let data = sales();
        let mut series = series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None);
        series.entry_limit = 1;
        series.summary = crate::state::ChartSummaryV1::Sum;
        let line_type = crate::state::ChartTypeV1::Line;
        assert_eq!(entry_keys(&series, line_type, &data), ["South"], "South has the highest value");
        assert_eq!(entry_keys_in_data(&series, line_type, &data), ["North", "South"]);
        let chart = chart_with(vec![series.clone()]);
        let drawn: Vec<String> = axis_input(&chart, &|_| Some(&data)).unwrap().series.into_iter().map(|line| line.name).collect();
        assert_eq!(drawn, ["South"]);
        // A filter that takes a value out leaves it in the data, as far as the editor is concerned.
        series.entry_limit = 0;
        series.filters = vec![crate::state::ChartFilterV1 {
            column: QueryColumnSourceV1::Field { source_id: None, name: "Region".to_string() },
            mode: crate::state::FilterModeV1::Only,
            values: vec!["North".to_string()],
            rules: None,
        }];
        assert_eq!(entry_keys(&series, line_type, &data), ["North"]);
        assert_eq!(entry_keys_in_data(&series, line_type, &data), ["North", "South"]);
    }

    #[test]
    fn the_editor_is_told_what_is_wrong_with_a_series_that_cannot_be_drawn() {
        let data = sales();
        let some = |key: &str| (key == QUERY_A).then_some(&data);
        let line_type = crate::state::ChartTypeV1::Line;
        let good = series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None);
        assert_eq!(series_problem(&good, line_type, &some), None);
        // The query has no result, and the key is not even a query of the report.
        let elsewhere = series_of_query("b", QUERY_B, "Month", "Sales", &[], None);
        assert!(series_problem(&elsewhere, line_type, &some).unwrap().contains("no result yet"));
        // A column that is not in the result is named.
        let gone = series_of_query("c", QUERY_A, "Day", "Sales", &[], None);
        assert_eq!(series_problem(&gone, line_type, &some).unwrap(), "The column Day is not in the query's result");
        let gone_group = series_of_query("d", QUERY_A, "Month", "Sales", &["Site"], None);
        assert!(series_problem(&gone_group, line_type, &some).unwrap().contains("Site"));
        // Nothing chosen yet.
        assert!(series_problem(&crate::state::ChartSeriesV1::default(), line_type, &some).unwrap().contains("Choose"));
        // Filters that take every row away.
        let mut filtered = series_of_query("e", QUERY_A, "Month", "Sales", &[], None);
        filtered.filters = vec![crate::state::ChartFilterV1 {
            column: QueryColumnSourceV1::Field { source_id: None, name: "Region".to_string() },
            mode: crate::state::FilterModeV1::Only,
            values: vec!["Nowhere".to_string()],
            rules: None,
        }];
        assert_eq!(series_problem(&filtered, line_type, &some).unwrap(), "No rows pass its filters");
        // For the chart: nothing is said when something draws, and hidden series are not blamed.
        let mut chart = chart_with(vec![good.clone(), gone.clone()]);
        assert!(chart_problems(&chart, &some).is_empty(), "one series draws, so the chart does");
        chart.series = vec![gone.clone()];
        assert_eq!(chart_problems(&chart, &some).len(), 1);
        chart.series[0].hidden = true;
        assert_eq!(chart_problems(&chart, &some), ["Every series is hidden"]);
    }

    #[test]
    fn lines_of_both_sides_make_two_value_axes_and_lines_all_on_one_side_make_one() {
        use crate::state::ChartYAxisV1 as Side;
        let data = sales();
        let mut chart = chart_with(vec![
            series_of_query("a", QUERY_A, "Month", "Sales", &[], None),
            series_of_query("b", QUERY_A, "Month", "Sales", &[], None),
        ]);
        let draw = |chart: &crate::state::ChartObjectV1| axis_input(chart, &|_| Some(&data)).unwrap();
        // Left is what a series uses when it does not say, so a chart from before the choice is as it was.
        let before = draw(&chart);
        assert!(!before.two_y_axes && before.series.iter().all(|line| line.y_axis_index == 0));
        chart.series[1].y_axis = Side::Right;
        let both = draw(&chart);
        assert!(both.two_y_axes);
        assert_eq!(both.series.iter().map(|line| line.y_axis_index).collect::<Vec<_>>(), [0, 1]);
        assert!(chart.uses_both_y_axes());
        // All on the right is still one axis, which the chart draws as the first.
        chart.series[0].y_axis = Side::Right;
        let right_only = draw(&chart);
        assert!(!right_only.two_y_axes && right_only.series.iter().all(|line| line.y_axis_index == 0));
        assert!(!chart.uses_both_y_axes());
        // A hidden series does not count, so hiding the only one on a side leaves one axis.
        chart.series[0].y_axis = Side::Left;
        chart.series[0].hidden = true;
        assert!(!chart.uses_both_y_axes() && !draw(&chart).two_y_axes);
        // The text around the labels of the right axis is its own.
        chart.series[0].hidden = false;
        chart.style.insert(crate::chart_style::right_id(crate::chart_style::ID_Y_SUFFIX), serde_json::json!(" %"));
        let input = draw(&chart);
        assert_eq!((input.y2_suffix.as_str(), input.y_suffix.as_str()), (" %", ""));
    }

    #[test]
    fn a_column_that_is_not_a_number_can_be_counted_and_nothing_else() {
        let data = sales();
        // Counting works on any column; adding up needs numbers, and the editor is told so.
        assert_eq!(summaries_for(DataKind::Text), [ChartSummaryV1::Count]);
        assert_eq!(summaries_for(DataKind::Date), [ChartSummaryV1::Count]);
        assert_eq!(summaries_for(DataKind::Number), ChartSummaryV1::ALL);
        assert_eq!(summaries_for(DataKind::Unknown), ChartSummaryV1::ALL, "a column of unknown kind is let through");
        let mut series = series_of_query("a", QUERY_A, "Month", "Region", &[], None);
        series.summary = ChartSummaryV1::Count;
        let chart = chart_with(vec![series.clone()]);
        let input = axis_input(&chart, &|_| Some(&data)).unwrap();
        assert_eq!(input.categories, ["Jan", "Feb", "Mar"]);
        assert_eq!(input.series[0].values, [Some(2.0), Some(2.0), Some(1.0)], "the rows of each month, counted");
        let line_type = crate::state::ChartTypeV1::Line;
        assert_eq!(series_problem(&series, line_type, &|_| Some(&data)), None);
        series.summary = ChartSummaryV1::Sum;
        assert_eq!(
            series_problem(&series, line_type, &|_| Some(&data)).unwrap(),
            "The column Region is not a number, so its rows can only be counted: choose Count to combine them"
        );
        // A number column keeps all the ways, and with no number column the values start on another one.
        let words = result(vec![column("Day", DataKind::Date), column("Name", DataKind::Text), column("Site", DataKind::Text)], &[]);
        assert_eq!(default_columns(&words, crate::state::ChartTypeV1::Line), [(ROLE_CATEGORIES, 0), (ROLE_VALUES, 1)]);
    }

    #[test]
    fn legend_entries_with_the_same_text_and_colour_are_listed_once_when_asked() {
        let entry = |name: &str, color: &str| (name.to_string(), Some(color.to_string()));
        let entries = vec![entry("North", "#111111"), entry("North", "#222222"), entry("North", "#111111"), entry("", "#111111"), entry("South", "#111111"), entry("South", "#111111")];
        // The first of each is kept; the same text in another colour is another entry; no text is not an entry.
        assert_eq!(repeated_legend_entries(&entries, false), [2, 5]);
        // The last of each is kept, for a pie whose outermost ring is the one that is read.
        assert_eq!(repeated_legend_entries(&entries, true), [0, 4]);
        assert!(repeated_legend_entries(&[entry("a", "#111111"), entry("b", "#111111")], false).is_empty());
    }

    #[test]
    fn two_lines_with_the_same_text_and_colour_have_one_legend_entry_only_when_asked_and_both_are_drawn() {
        let data = sales();
        let mut chart = chart_with(vec![
            series_of_query("a", QUERY_A, "Month", "Sales", &[], Some("#4c78a8")),
            series_of_query("b", QUERY_A, "Month", "Sales", &[], Some("#4c78a8")),
        ]);
        let names = |chart: &crate::state::ChartObjectV1| axis_input(chart, &|_| Some(&data)).unwrap().series.into_iter().map(|line| line.name).collect::<Vec<_>>();
        assert_eq!(names(&chart), ["Sales", "Sales"], "off by default");
        chart.style.insert(crate::chart_style::ID_LEGEND_UNIQUE.to_string(), serde_json::json!(true));
        assert!(legend_lists_entries_once(&chart));
        let input = axis_input(&chart, &|_| Some(&data)).unwrap();
        assert_eq!(input.series.iter().map(|line| line.name.as_str()).collect::<Vec<_>>(), ["Sales", ""]);
        assert_eq!(input.series.len(), 2, "the line is still drawn, with its values");
        assert!(input.series[1].values.iter().any(Option::is_some));
        // The same text in another colour is another entry.
        chart.series[1].color = Some("#f58518".to_string());
        assert_eq!(names(&chart), ["Sales", "Sales"]);
    }

    #[test]
    fn a_bar_chart_is_drawn_from_the_same_data_as_a_line_chart_and_stacks_only_when_asked() {
        use crate::chart_render::{AxisKind, Stacking};
        use crate::state::ChartTypeV1;
        let data = sales();
        let mut chart = chart_with(vec![series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None)]);
        let draw = |chart: &crate::state::ChartObjectV1| axis_input(chart, &|_| Some(&data)).unwrap();
        let line = draw(&chart);
        assert_eq!((line.kind, line.stacking), (AxisKind::Line, Stacking::SideBySide));
        chart.set_chart_type(Some(ChartTypeV1::Bar));
        let bars = draw(&chart);
        assert_eq!((bars.kind, bars.stacking), (AxisKind::Bar, Stacking::SideBySide));
        assert_eq!((bars.categories.clone(), bars.series.clone()), (line.categories, line.series), "the same bars as lines");
        chart.style.insert(crate::chart_style::ID_STACKING.to_string(), serde_json::json!("stack"));
        assert_eq!(draw(&chart).stacking, Stacking::Stacked);
        chart.style.insert(crate::chart_style::ID_STACKING.to_string(), serde_json::json!("percent"));
        assert_eq!(draw(&chart).stacking, Stacking::Shares);
        chart.set_chart_type(Some(ChartTypeV1::HorizontalBar));
        let across = draw(&chart);
        assert_eq!(across.kind, AxisKind::HorizontalBar);
        // The library puts the first of them at the bottom, so they are handed to it last first, with the values.
        let upright = { let mut up = bars.categories.clone(); up.reverse(); up };
        assert_eq!(across.categories, upright);
        let mut first = bars.series[0].values.clone();
        first.reverse();
        assert_eq!(across.series[0].values, first);
        // Only bars stack: a line chart that was once a stacked bar chart is drawn as lines.
        chart.set_chart_type(Some(ChartTypeV1::Line));
        assert_eq!(draw(&chart).stacking, Stacking::SideBySide);
        // Bars are measured on the one value axis along the bottom, whatever side a series asked for.
        chart.set_chart_type(Some(ChartTypeV1::HorizontalBar));
        chart.series.push(series_of_query("b", QUERY_A, "Month", "Sales", &[], None));
        chart.series[1].y_axis = crate::state::ChartYAxisV1::Right;
        assert!(!draw(&chart).two_y_axes && !chart.uses_both_y_axes());
        chart.set_chart_type(Some(ChartTypeV1::Bar));
        assert!(draw(&chart).two_y_axes && chart.uses_both_y_axes());
    }

    #[test]
    fn an_area_chart_is_drawn_from_the_data_of_a_line_chart_and_stacks_by_its_own_setting() {
        use crate::chart_render::{AxisKind, Stacking};
        use crate::state::ChartTypeV1;
        let data = sales();
        let mut chart = chart_with(vec![series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None)]);
        let draw = |chart: &crate::state::ChartObjectV1| axis_input(chart, &|_| Some(&data)).unwrap();
        let line = draw(&chart);
        chart.set_chart_type(Some(ChartTypeV1::Area));
        let area = draw(&chart);
        assert_eq!((area.kind, area.stacking), (AxisKind::Line, Stacking::SideBySide), "the library's line chart, with the areas filled");
        assert_eq!((area.categories.clone(), area.series.clone()), (line.categories, line.series), "the same lines");
        assert_eq!(area.style.chart.get("series_fill"), Some(&serde_json::json!(true)));
        // How areas stand together is the areas' own setting, not the bars'.
        chart.style.insert(crate::chart_style::ID_STACKING.to_string(), serde_json::json!("stack"));
        assert_eq!(draw(&chart).stacking, Stacking::SideBySide);
        chart.style.insert(crate::chart_style::ID_AREA_STACKING.to_string(), serde_json::json!("stack"));
        assert_eq!(draw(&chart).stacking, Stacking::Stacked);
        chart.style.insert(crate::chart_style::ID_AREA_STACKING.to_string(), serde_json::json!("percent"));
        assert_eq!(draw(&chart).stacking, Stacking::Shares);
        chart.set_chart_type(Some(ChartTypeV1::Line));
        assert_eq!(draw(&chart).stacking, Stacking::SideBySide, "a line chart that was once a stacked area chart is drawn as lines");
    }

    #[test]
    fn a_histogram_is_a_sample_for_each_group_of_the_values_and_has_no_categories() {
        use crate::chart_render::{AxisKind, Stacking};
        use crate::state::{ChartEntryV1, ChartTypeV1, QueryColumnSourceV1, ROLE_VALUES};
        let data = sales();
        let mut series = series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None);
        series.roles.remove(ROLE_CATEGORIES);
        let mut chart = chart_with(vec![series]);
        chart.set_chart_type(Some(ChartTypeV1::Histogram));
        let draw = |chart: &crate::state::ChartObjectV1| match chart_input(chart, &|_| Some(&data)) {
            Some(crate::chart_render::ChartInput::Axis(input)) => input,
            other => panic!("a chart on axes: {other:?}"),
        };
        let input = draw(&chart);
        assert_eq!(input.kind, AxisKind::Histogram);
        assert!(input.categories.is_empty(), "the values are all there is");
        let regions: Vec<String> = input.series.iter().map(|sample| sample.name.clone()).collect();
        assert!(regions.len() > 1, "a sample for each region: {regions:?}");
        let total: usize = input.series.iter().map(|sample| sample.values.len()).sum();
        assert!(total > 0 && total <= data.rows.len(), "the rows with a number are the values of some sample: {total}");
        assert!(input.series.iter().all(|sample| sample.color.is_some()));
        // Chosen: over each other, or stacked; and an entry that is hidden is left out.
        assert_eq!(input.stacking, Stacking::SideBySide);
        chart.style.insert(crate::chart_style::ID_HISTOGRAM_STACKING.to_string(), serde_json::json!("stack"));
        assert_eq!(draw(&chart).stacking, Stacking::Stacked);
        let first = regions[0].clone();
        chart.series[0].entries.insert(first.clone(), ChartEntryV1 { hidden: true, ..Default::default() });
        assert!(draw(&chart).series.iter().all(|sample| sample.name != first));
        let _ = QueryColumnSourceV1::Field { source_id: None, name: String::new() };
    }

    #[test]
    fn a_scatter_chart_starts_with_the_first_two_numbers_for_its_two_axes() {
        let data = result(vec![column("Name", DataKind::Text), column("Height", DataKind::Number), column("When", DataKind::Date), column("Weight", DataKind::Number)], &[]);
        assert_eq!(default_columns(&data, crate::state::ChartTypeV1::Scatter), [(ROLE_CATEGORIES, 1), (ROLE_VALUES, 3)]);
        let one = result(vec![column("Name", DataKind::Text), column("Height", DataKind::Number)], &[]);
        assert_eq!(default_columns(&one, crate::state::ChartTypeV1::Scatter), [(ROLE_CATEGORIES, 1)]);
        assert!(default_columns(&result(vec![column("Name", DataKind::Text)], &[]), crate::state::ChartTypeV1::Scatter).is_empty());
    }

    #[test]
    fn an_entry_can_be_given_a_label_for_the_legend() {
        use crate::state::ChartEntryV1;
        let data = sales();
        let mut chart = chart_with(vec![series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None)]);
        chart.series[0].entries.insert("South".to_string(), ChartEntryV1 { name: "  Southern region ".to_string(), ..Default::default() });
        chart.series[0].entries.insert("North".to_string(), ChartEntryV1 { name: "   ".to_string(), ..Default::default() });
        let names: Vec<String> = axis_input(&chart, &|_| Some(&data)).unwrap().series.into_iter().map(|line| line.name).collect();
        assert_eq!(names, ["North", "Southern region"], "a blank label changes nothing, and the label is trimmed");
        // A series without a group is labelled by its own name.
        let mut plain = chart_with(vec![series_of_query("b", QUERY_A, "Month", "Sales", &[], None)]);
        plain.series[0].name = "Takings".to_string();
        assert_eq!(axis_input(&plain, &|_| Some(&data)).unwrap().series[0].name, "Takings");
    }

    #[test]
    fn an_entry_for_a_value_that_is_not_there_changes_nothing_and_keeps_its_colour_free() {
        use crate::state::ChartEntryV1;
        let data = sales();
        let mut chart = chart_with(vec![series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None)]);
        let reserved = crate::state::SERIES_PALETTE[0].to_string();
        chart.series[0].entries.insert("Location 1".to_string(), ChartEntryV1 { color: Some(reserved.clone()), ..Default::default() });
        let lines = axis_input(&chart, &|_| Some(&data)).unwrap().series;
        assert_eq!(lines.len(), 2, "no line for a value that has no rows");
        assert!(lines.iter().all(|line| line.color.as_deref() != Some(reserved.as_str())), "the colour of the missing entry is not given away");
    }

    #[test]
    fn entry_keys_are_the_group_values_or_one_empty_key_without_a_group() {
        let data = sales();
        let grouped = series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None);
        let plain = series_of_query("b", QUERY_A, "Month", "Sales", &[], None);
        assert_eq!(entry_keys(&grouped, crate::state::ChartTypeV1::Line, &data), ["North", "South"]);
        assert_eq!(entry_keys(&plain, crate::state::ChartTypeV1::Line, &data), [""]);
        assert_eq!(entry_title(&plain, ""), series_title(&plain));
        assert_eq!(entry_title(&grouped, "North"), "North");
    }

    #[test]
    fn several_series_put_the_series_name_before_a_group() {
        let data = sales();
        let chart = chart_with(vec![
            series_of_query("a", QUERY_A, "Month", "Sales", &["Region"], None),
            series_of_query("b", QUERY_A, "Month", "Sales", &[], None),
        ]);
        let names: Vec<String> = axis_input(&chart, &|_| Some(&data)).unwrap().series.into_iter().map(|line| line.name).collect();
        assert_eq!(names, ["Sales \u{b7} North", "Sales \u{b7} South", "Sales"]);
    }

    #[test]
    fn a_series_that_cannot_be_read_adds_nothing_and_a_chart_with_nothing_has_no_input() {
        let data = sales();
        let missing_column = series_of_query("a", QUERY_A, "Month", "Gone", &[], None);
        let other_query = series_of_query("b", QUERY_B, "Month", "Sales", &[], Some("#f58518"));
        let good = series_of_query("c", QUERY_A, "Month", "Sales", &[], Some("#4c78a8"));
        let chart = chart_with(vec![missing_column.clone(), other_query.clone(), good]);
        let input = axis_input(&chart, &|key| (key == QUERY_A).then_some(&data)).unwrap();
        assert_eq!(input.series.len(), 1, "only the series that can be read draws");
        assert!(axis_input(&chart_with(vec![missing_column, other_query]), &|key| (key == QUERY_A).then_some(&data)).is_none());
        assert!(axis_input(&chart_with(vec![]), &|_| Some(&data)).is_none());
        assert!(axis_input(&crate::state::ChartObjectV1::default(), &|_| Some(&data)).is_none(), "no type, no chart");
    }

    #[test]
    fn a_filter_drops_the_rows_that_fail_it_before_anything_else() {
        use crate::state::{ChartFilterV1, FilterModeV1};
        let data = sales();
        let region = QueryColumnSourceV1::Field { source_id: None, name: "Region".to_string() };
        let only_north = [ChartFilterV1 { column: region.clone(), mode: FilterModeV1::Only, values: vec!["North".to_string()], rules: None }];
        let filters = resolve_filters(&data, &only_north);
        let lines = expand_series(&data, 0, 2, &[], &filters, ChartSummaryV1::Sum);
        let points: Vec<(&str, Option<f64>)> = lines[0].points.iter().map(|point| (point.category.as_str(), point.value)).collect();
        assert_eq!(points, [("Jan", Some(10.0)), ("Feb", Some(15.0)), ("Mar", None)]);
        let check = check_series(&data, 0, 2, &[], &filters, ChartSummaryV1::Sum);
        assert_eq!((check.rows, check.rows_used), (6, 3));
        // Two filters both have to pass; a filter on a column that is gone is left out.
        let month = QueryColumnSourceV1::Field { source_id: None, name: "Month".to_string() };
        let gone = QueryColumnSourceV1::Field { source_id: None, name: "Gone".to_string() };
        let two = [
            ChartFilterV1 { column: region, mode: FilterModeV1::Only, values: vec!["North".to_string()], rules: None },
            ChartFilterV1 { column: month, mode: FilterModeV1::Except, values: vec!["Jan".to_string()], rules: None },
            ChartFilterV1 { column: gone, mode: FilterModeV1::Only, values: vec![], rules: None },
        ];
        let filters = resolve_filters(&data, &two);
        assert_eq!(filters.len(), 2);
        let lines = expand_series(&data, 0, 2, &[], &filters, ChartSummaryV1::AsIs);
        assert_eq!(lines[0].points.iter().map(|point| point.category.as_str()).collect::<Vec<_>>(), ["Feb", "Mar"]);
    }

    #[test]
    fn rules_apply_first_and_the_ticked_values_apply_to_what_passed_them() {
        use crate::state::{ChartFilterV1, FilterModeV1, FilterRuleV1, FilterRulesV1, TextOpV1};
        let data = sales();
        let region = QueryColumnSourceV1::Field { source_id: None, name: "Region".to_string() };
        let rules = |any, rules| Some(FilterRulesV1 { any, rules });
        let starts = |value: &str| FilterRuleV1::Text { op: TextOpV1::StartsWith, value: value.to_string(), ignore_case: true };
        let count = |filter: ChartFilterV1| {
            let filters = resolve_filters(&data, std::slice::from_ref(&filter));
            check_series(&data, 0, 2, &[], &filters, ChartSummaryV1::Sum).rows_used
        };
        let filter = |mode, values: &[&str], rules| ChartFilterV1 { column: region.clone(), mode, values: values.iter().map(|v| v.to_string()).collect(), rules };
        // Three rows are North, three are South.
        assert_eq!(count(filter(FilterModeV1::Except, &[], rules(false, vec![starts("no")]))), 3, "the rule alone");
        assert_eq!(count(filter(FilterModeV1::Except, &[], rules(false, vec![starts("no"), starts("so")]))), 0, "no region is both");
        assert_eq!(count(filter(FilterModeV1::Except, &[], rules(true, vec![starts("no"), starts("so")]))), 6, "either");
        // The ticked values are then taken from what passed: South is ticked, but the rule keeps only North.
        assert_eq!(count(filter(FilterModeV1::Only, &["South"], rules(false, vec![starts("no")]))), 0);
        assert_eq!(count(filter(FilterModeV1::Only, &["North"], rules(false, vec![starts("no")]))), 3);
        assert_eq!(count(filter(FilterModeV1::Except, &["North"], rules(true, vec![starts("no"), starts("so")]))), 3, "all but North, of those the rules let in");
        // The list shows the values that pass the rules.
        let compiled = crate::chart_rules::compile(&rules(false, vec![starts("no")]).unwrap(), &data, 1, chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap());
        assert_eq!(distinct_values_passing(&data, 1, 10, Some(&compiled)).0, ["North"]);
        assert_eq!(distinct_values_passing(&data, 1, 10, None).0, ["North", "South"]);
    }

    #[test]
    fn a_chart_draws_only_what_the_filters_of_its_series_let_through() {
        use crate::state::{ChartFilterV1, FilterModeV1};
        let data = sales();
        let mut series = series_of_query("a", QUERY_A, "Month", "Sales", &[], Some("#4c78a8"));
        series.filters = vec![ChartFilterV1 {
            column: QueryColumnSourceV1::Field { source_id: None, name: "Region".to_string() },
            mode: FilterModeV1::Except,
            values: vec!["South".to_string()],
            rules: None,
        }];
        let input = axis_input(&chart_with(vec![series]), &|_| Some(&data)).unwrap();
        assert_eq!(input.categories, ["Jan", "Feb", "Mar"]);
        assert_eq!(input.series[0].values, [Some(10.0), Some(15.0), None]);
    }

    #[test]
    fn the_values_of_a_column_are_listed_once_sorted_with_blanks_named() {
        let data = result(
            vec![column("Region", DataKind::Text), column("Year", DataKind::Number)],
            &[
                &[Some("South"), Some("10")],
                &[Some("north"), Some("9")],
                &[None, Some("10")],
                &[Some("South"), None],
            ],
        );
        assert_eq!(distinct_values(&data, 0, 10), (vec!["north".to_string(), "South".to_string(), "(blank)".to_string()], false));
        assert_eq!(distinct_values(&data, 1, 10).0, ["9", "10", "(blank)"]);
        let (limited, more) = distinct_values(&data, 0, 2);
        assert_eq!((limited.len(), more), (2, true));
    }

    #[test]
    fn the_axis_text_of_the_chart_goes_with_the_lines() {
        let data = sales();
        let mut chart = chart_with(vec![series_of_query("a", QUERY_A, "Month", "Sales", &[], Some("#4c78a8"))]);
        chart.set_style_text(crate::state::STYLE_Y_PREFIX, "$");
        chart.set_style_text(crate::state::STYLE_X_SUFFIX, " (month)");
        let input = axis_input(&chart, &|_| Some(&data)).unwrap();
        assert_eq!((input.y_prefix.as_str(), input.y_suffix.as_str()), ("$", ""));
        assert_eq!(input.x_suffix, " (month)");
    }

    #[test]
    fn the_categories_are_written_in_the_format_the_series_chose() {
        use crate::formatting::{ColumnDataFormatV1, NumberFormat, NumberMode};
        let data = result(
            vec![column("ts", DataKind::Number), column("Sales", DataKind::Number)],
            &[&[Some("1765152000000"), Some("1")], &[Some("1765238400000"), Some("2")]],
        );
        let mut series = series_of_query("a", QUERY_A, "ts", "Sales", &[], Some("#4c78a8"));
        // As the application shows them: the numbers as they are.
        let plain = axis_input(&chart_with(vec![series.clone()]), &|_| Some(&data)).unwrap();
        assert_eq!(plain.categories, ["1765152000000", "1765238400000"]);
        // As dates, with the epoch format and a pattern.
        series.formats.insert(
            ROLE_CATEGORIES.to_string(),
            ColumnDataFormatV1::Number {
                format: Some(NumberFormat {
                    mode: NumberMode::EpochMilliseconds,
                    timezone: "UTC".to_string(),
                    pattern: "MMM D".to_string(),
                    ..NumberFormat::default()
                }),
            },
        );
        let dated = axis_input(&chart_with(vec![series]), &|_| Some(&data)).unwrap();
        assert_eq!(dated.categories, ["Dec 8", "Dec 9"]);
        assert_eq!(dated.series[0].values, [Some(1.0), Some(2.0)], "only the labels change");
    }
}
