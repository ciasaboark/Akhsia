//! What a chart makes of a query's result: which of its columns a series can use, the columns a
//! new series starts with, and a check of how many points a series would draw.
//!
//! Everything here works on plain values, so it can be tested without a window.

use crate::formatting::DataKind;
use crate::state::{ChartSummaryV1, ChartTypeV1, QueryColumnSourceV1, QueryResult, RoleColumnV1, ROLE_CATEGORIES, ROLE_LABELS, ROLE_VALUES};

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

/// How a series would come out of a result, for telling the user what to expect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DataCheck {
    /// How many rows the result has.
    pub(crate) rows: usize,
    /// How many points the series would draw.
    pub(crate) points: usize,
    /// How many values are not numbers (or are blank) and are left out.
    pub(crate) skipped: usize,
    /// Whether some category appears in more than one row.
    pub(crate) repeated_categories: bool,
}

/// Works out what a series with these columns draws from a result.
///
/// Rows without a category are left out. With no summary, every other row is a point; with one,
/// the rows that share a category make one.
pub(crate) fn check_series(result: &QueryResult, categories: usize, values: usize, summary: ChartSummaryV1) -> DataCheck {
    let mut check = DataCheck { rows: result.rows.len(), ..Default::default() };
    let mut seen: Vec<&str> = Vec::new();
    let mut with_category = 0;
    for row in &result.rows {
        let Some(category) = row.values.get(categories).and_then(|cell| cell.text.as_deref()) else {
            continue;
        };
        with_category += 1;
        if !seen.contains(&category) {
            seen.push(category);
        }
        let is_number = row
            .values
            .get(values)
            .and_then(|cell| cell.text.as_deref())
            .is_some_and(|text| text.trim().parse::<f64>().is_ok_and(f64::is_finite));
        if !is_number && summary != ChartSummaryV1::Count {
            check.skipped += 1;
        }
    }
    check.repeated_categories = with_category > seen.len();
    check.points = if summary == ChartSummaryV1::AsIs { with_category } else { seen.len() };
    check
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
    fn the_check_counts_points_and_tells_what_is_left_out() {
        let result = sales();
        let as_is = check_series(&result, 0, 2, ChartSummaryV1::AsIs);
        assert_eq!(as_is, DataCheck { rows: 6, points: 5, skipped: 2, repeated_categories: true });
        let summed = check_series(&result, 0, 2, ChartSummaryV1::Sum);
        assert_eq!((summed.points, summed.repeated_categories), (3, true), "Jan, Feb and Mar");
        let counted = check_series(&result, 0, 2, ChartSummaryV1::Count);
        assert_eq!(counted.skipped, 0, "counting rows needs no numbers");
    }

    #[test]
    fn a_result_without_repeated_categories_says_so() {
        let result = result(
            vec![column("Month", DataKind::Text), column("Sales", DataKind::Number)],
            &[&[Some("Jan"), Some("1")], &[Some("Feb"), Some("2.5")]],
        );
        let check = check_series(&result, 0, 1, ChartSummaryV1::AsIs);
        assert_eq!(check, DataCheck { rows: 2, points: 2, skipped: 0, repeated_categories: false });
    }
}
