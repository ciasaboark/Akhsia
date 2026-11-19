//! What a chart makes of a query's result: which of its columns a series can use, the columns a
//! new series starts with, and a check of how many points a series would draw.
//!
//! Everything here works on plain values, so it can be tested without a window.

use crate::formatting::DataKind;
use crate::state::{
    ChartSummaryV1, ChartTypeV1, QueryColumnSourceV1, QueryResult, ROLE_CATEGORIES, ROLE_LABELS, ROLE_VALUES, RoleColumnV1,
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

/// Returns the column each role starts with for a result: the first column that is not a number
/// (or the first column) for the categories, and the first number that is not already taken for
/// the values. Roles that are optional start empty.
pub(crate) fn default_columns(result: &QueryResult, chart_type: ChartTypeV1) -> Vec<(&'static str, usize)> {
    let mut chosen: Vec<(&'static str, usize)> = Vec::new();
    let label_role = chart_type
        .roles()
        .iter()
        .find(|role| role.id == ROLE_CATEGORIES || role.id == ROLE_LABELS)
        .map(|role| role.id);
    let is_number = |index: usize| result.columns[index].kind == DataKind::Number;
    let categories = (0..result.columns.len()).find(|index| !is_number(*index)).or_else(|| (!result.columns.is_empty()).then_some(0));
    if let (Some(role), Some(index)) = (label_role, categories) {
        chosen.push((role, index));
    }
    let taken = categories;
    let values = (0..result.columns.len())
        .find(|index| Some(*index) != taken && result.columns[*index].kind == DataKind::Number)
        .or_else(|| (0..result.columns.len()).find(|index| Some(*index) != taken && kind_fits(RoleColumnV1::Numeric, result.columns[*index].kind)));
    if let Some(index) = values {
        chosen.push((ROLE_VALUES, index));
    }
    chosen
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
fn compare_group_values(a: &str, b: &str) -> std::cmp::Ordering {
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
const BLANK_GROUP: &str = "(blank)";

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
/// Rows are walked once. A row with no category is left out. Rows that share the values of the
/// group columns belong to one line; the lines are sorted by those values, in the order the group
/// columns are listed. Within a line, rows that share a category make one point when there is a
/// summary, and each row is a point of its own when there is none. A value that is not a number
/// leaves a gap (or is left out of a summary).
pub(crate) fn expand_series(
    result: &QueryResult,
    categories: usize,
    value: usize,
    groups: &[usize],
    summary: ChartSummaryV1,
) -> Vec<ChartLine> {
    struct Accumulating {
        key: Vec<String>,
        /// Each point: its category, the numbers that make it, and how many rows it has.
        points: Vec<(String, Vec<f64>, usize, bool)>,
    }
    let mut lines: Vec<Accumulating> = Vec::new();
    for row in &result.rows {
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
    summary: ChartSummaryV1,
) -> DataCheck {
    let lines = expand_series(result, categories, value, groups, summary);
    let mut check = DataCheck { rows: result.rows.len(), lines: lines.len(), ..Default::default() };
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
        let lines = expand_series(&sales(), 0, 2, &[], ChartSummaryV1::AsIs);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].group, "");
        let points: Vec<(&str, Option<f64>)> = lines[0].points.iter().map(|point| (point.category.as_str(), point.value)).collect();
        assert_eq!(points, [("Jan", Some(10.0)), ("Jan", Some(20.0)), ("Feb", Some(15.0)), ("Feb", None), ("Mar", None)]);
    }

    #[test]
    fn a_summary_makes_one_point_for_each_category() {
        let line = &expand_series(&sales(), 0, 2, &[], ChartSummaryV1::Sum)[0];
        let points: Vec<(&str, Option<f64>)> = line.points.iter().map(|point| (point.category.as_str(), point.value)).collect();
        assert_eq!(points, [("Jan", Some(30.0)), ("Feb", Some(15.0)), ("Mar", None)], "Mar has no number to add");
        let average = &expand_series(&sales(), 0, 2, &[], ChartSummaryV1::Average)[0];
        assert_eq!(average.points[0].value, Some(15.0));
        let count = &expand_series(&sales(), 0, 2, &[], ChartSummaryV1::Count)[0];
        assert_eq!(count.points.iter().map(|point| point.value).collect::<Vec<_>>(), [Some(2.0), Some(2.0), Some(1.0)]);
        let min = &expand_series(&sales(), 0, 2, &[], ChartSummaryV1::Min)[0];
        let max = &expand_series(&sales(), 0, 2, &[], ChartSummaryV1::Max)[0];
        assert_eq!((min.points[0].value, max.points[0].value), (Some(10.0), Some(20.0)));
    }

    #[test]
    fn a_group_column_makes_a_line_for_each_value_found() {
        let lines = expand_series(&sales(), 0, 2, &[1], ChartSummaryV1::AsIs);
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
            expand_series(&data, 0, 3, groups, ChartSummaryV1::Sum).into_iter().map(|line| line.group).collect::<Vec<_>>()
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
        let names: Vec<String> = expand_series(&data, 0, 2, &[1], ChartSummaryV1::Sum).into_iter().map(|line| line.group).collect();
        assert_eq!(names, ["9", "10", "(blank)"].map(String::from), "9 before 10, and the blank last");
    }

    #[test]
    fn the_check_counts_lines_and_points_and_tells_what_is_left_out() {
        let result = sales();
        let as_is = check_series(&result, 0, 2, &[], ChartSummaryV1::AsIs);
        assert_eq!(as_is, DataCheck { rows: 6, lines: 1, points: 5, skipped: 2, repeated_categories: true });
        let summed = check_series(&result, 0, 2, &[], ChartSummaryV1::Sum);
        assert_eq!((summed.points, summed.repeated_categories), (3, false), "Jan, Feb and Mar");
        assert_eq!(check_series(&result, 0, 2, &[], ChartSummaryV1::Count).skipped, 0, "counting rows needs no numbers");
        let grouped = check_series(&result, 0, 2, &[1], ChartSummaryV1::AsIs);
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
}
