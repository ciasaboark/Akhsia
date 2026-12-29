use crate::state::{QueryTableColumnV1, QueryTableObjectV1, ResultRow};
use crate::ui::workspace::page_layout::common::query_table_defaults::QueryTableTypographyV1;

/// Height of the query-table header row in page points.
pub(crate) const QUERY_TABLE_HEADER_HEIGHT_POINTS: f64 = 20.0;
/// Narrowest a column can be, so it can always be selected and show its resize handles.
pub(crate) const MIN_COLUMN_WIDTH_POINTS: f64 = 24.0;
/// Shortest a header row can be.
pub(crate) const MIN_HEADER_HEIGHT_POINTS: f64 = 14.0;
/// Shortest a body row can be.
pub(crate) const MIN_ROW_HEIGHT_POINTS: f64 = 10.0;
/// Height reserved for the query-table footer label in page points.
pub(crate) const QUERY_TABLE_FOOTER_HEIGHT_POINTS: f64 = 16.0;
/// Height of one query-table body row in page points.
pub(crate) const QUERY_TABLE_ROW_HEIGHT_POINTS: f64 = 18.0;

/// Finds the widest string by measured width instead of by character count.
///
/// This stays pure by delegating width measurement to the caller. The editor
/// and renderer can each pass their own font-specific measurement callback
/// without duplicating the "pick the widest label/value" logic.
pub(crate) fn widest_text_and_width<S, F>(values: &[S], measure_width: F) -> Option<(String, f64)>
where
    S: AsRef<str>,
    F: Fn(&str) -> f64,
{
    let mut widest: Option<(String, f64)> = None;
    for value in values {
        let text = value.as_ref();
        let width = measure_width(text);
        let should_replace = widest
            .as_ref()
            .map(|(_, current_width)| width > *current_width)
            .unwrap_or(true);
        if should_replace {
            widest = Some((text.to_string(), width));
        }
    }
    widest
}

/// Converts a measured text width into the final width reserved for a column.
///
/// Padding is added around the measured text, then the result is clamped to a
/// minimum usable width so narrow values still render like a table column.
pub(crate) fn required_query_table_column_width(
    measured_text_width: f64,
    horizontal_padding_points: f64,
    minimum_width_points: f64,
) -> f64 {
    (measured_text_width + horizontal_padding_points)
        .max(minimum_width_points)
        .max(1.0)
}

/// Gathers the header and visible cell strings that should be considered when measuring each query-table column.
///
/// Returns one candidate list per visible column, in visible column order.
/// Each candidate list starts with the column label, followed by visible cell values.
#[cfg(test)]
pub(crate) fn query_table_column_text_candidates(
    columns: &[QueryTableColumnV1],
    rows: &[ResultRow],
) -> Vec<Vec<String>> {
    let mut candidates: Vec<Vec<String>> = Vec::new();

    for column in columns.iter().filter(|column| column.visible) {
        let mut column_candidates = Vec::new();

        // Add column label as first candidate
        column_candidates.push(column.label.clone());

        // Add visible cell values for this column
        for row in rows {
            // Find the cell that maps to this column using last_seen_index.
            if let Some(index) = column.last_seen_index
                && let Some(cell) = row.values.get(index)
            {
                column_candidates.push(cell.text_or_null().to_string());
            }
        }

        candidates.push(column_candidates);
    }

    candidates
}

/// Converts the query-table text candidates into measured column widths using a width callback.
///
/// The helper uses `widest_text_and_width` to find the widest measured string in each column,
/// then applies padding and minimum width rules using `required_query_table_column_width`.
#[cfg(test)]
pub(crate) fn query_table_column_widths<F>(
    columns: &[QueryTableColumnV1],
    rows: &[ResultRow],
    measure_width: F,
    horizontal_padding_points: f64,
    minimum_width_points: f64,
) -> Vec<f64>
where
    F: Fn(&str) -> f64,
{
    let candidates = query_table_column_text_candidates(columns, rows);

    candidates
        .into_iter()
        .map(|column_candidates| {
            if let Some((_, measured_width)) =
                widest_text_and_width(&column_candidates, &measure_width)
            {
                required_query_table_column_width(
                    measured_width,
                    horizontal_padding_points,
                    minimum_width_points,
                )
            } else {
                minimum_width_points
            }
        })
        .collect()
}

/// Measures query-table column widths using the shared typography defaults.
///
/// The caller supplies the actual text-measure callback so UI code can use
/// Pango while backend-only code can use a deterministic approximation.
pub(crate) fn measure_query_table_column_widths<F>(
    columns: &[QueryTableColumnV1],
    result: &crate::state::QueryResult,
    formats: &crate::formatting::FormatSettings,
    typography: &QueryTableTypographyV1,
    measure_text: F,
) -> Vec<f64>
where
    F: Fn(&str, f64) -> f64,
{
    columns
        .iter()
        .filter(|column| column.visible)
        .enumerate()
        .map(|(visible_index, column)| {
            let formatter = super::column_text::column_formatter(formats, column, visible_index, Some(result));
            let label_width = widest_text_and_width(std::slice::from_ref(&column.label), |text| {
                measure_text(text, typography.header_font_size_points)
            })
            .map(|(_, width)| width)
            .unwrap_or(0.0);

            let cell_values: Vec<String> = column
                .last_seen_index
                .map(|index| {
                    result
                        .rows
                        .iter()
                        .filter_map(|row| row.values.get(index))
                        .map(|cell| formatter.text(cell.text.as_deref()).into_owned())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let cell_width = widest_text_and_width(&cell_values, |text| {
                measure_text(text, typography.body_font_size_points)
            })
            .map(|(_, width)| width)
            .unwrap_or(0.0);

            required_query_table_column_width(
                label_width.max(cell_width),
                typography.column_padding_points * 2.0,
                typography.minimum_column_width_points,
            )
        })
        .collect()
}

/// Applies measured query-table widths back into the saved model.
pub(crate) fn apply_query_table_column_widths(table: &mut QueryTableObjectV1, widths: Vec<f64>) {
    for (column, width) in table
        .columns
        .iter_mut()
        .filter(|column| column.visible)
        .zip(widths)
    {
        column.width = width.max(1.0);
    }
}

/// Space table borders take, which counts toward whether a column fits on a page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ColumnFit {
    /// Width taken after every column by the between-columns border.
    pub(crate) per_column: f64,
    /// Width taken once by the outer border (half on each side).
    pub(crate) fixed: f64,
    /// Extra header height beyond the default, which leaves less room for rows.
    pub(crate) header_extra: f64,
    /// Height of a body row; zero means the default.
    pub(crate) row_height: f64,
}

impl ColumnFit {
    /// No border space; used where borders are unknown.
    pub(crate) const NONE: Self = Self { per_column: 0.0, fixed: 0.0, header_extra: 0.0, row_height: 0.0 };

    /// Returns the space the enabled borders take.
    pub(crate) fn from_borders(borders: &crate::state::TableBordersV1) -> Self {
        let width = |stroke: &Option<crate::state::StrokeV1>| {
            stroke
                .as_ref()
                .map_or(0.0, |stroke| crate::state::length_to_points(stroke.width).max(0.25))
        };
        Self {
            per_column: width(&borders.between_columns),
            fixed: width(&borders.outer),
            header_extra: 0.0,
            row_height: 0.0,
        }
    }

    /// Returns the space the table's borders and taller header take.
    pub(crate) fn from_table(table: &crate::state::QueryTableObjectV1) -> Self {
        Self {
            header_extra: (table.header_height - QUERY_TABLE_HEADER_HEIGHT_POINTS).max(0.0),
            row_height: table.row_height,
            ..Self::from_borders(&table.borders)
        }
    }

    /// Returns the height to paginate rows with once a taller header and the row height are
    /// accounted for.
    ///
    /// Pagination counts rows of the default height, so a different row height is turned into
    /// the height that holds the same number of default rows.
    pub(crate) fn rows_height(&self, table_height_points: f64) -> f64 {
        let reserved = QUERY_TABLE_HEADER_HEIGHT_POINTS + QUERY_TABLE_FOOTER_HEIGHT_POINTS;
        let height = table_height_points - self.header_extra;
        if self.row_height <= 0.0 || (self.row_height - QUERY_TABLE_ROW_HEIGHT_POINTS).abs() < f64::EPSILON {
            return height;
        }
        let scale = QUERY_TABLE_ROW_HEIGHT_POINTS / self.row_height.max(MIN_ROW_HEIGHT_POINTS);
        reserved + (height - reserved) * scale
    }

    /// Returns the width a column occupies, including its trailing border.
    pub(crate) fn column_pitch(&self, column: &QueryTableColumnV1, table_width_points: f64) -> f64 {
        let usable = (table_width_points - self.fixed).max(1.0);
        normalized_column_width(column).min(usable) + self.per_column
    }
}

/// Slices visible query-table columns into the pages they fit on, ignoring borders.
pub(crate) fn paginate_query_table_columns<'a>(
    columns: &'a [QueryTableColumnV1],
    table_width_points: f64,
) -> Vec<Vec<&'a QueryTableColumnV1>> {
    paginate_query_table_columns_fit(columns, table_width_points, ColumnFit::NONE)
}

/// Slices visible query-table columns into the pages they fit on, counting border space.
pub(crate) fn paginate_query_table_columns_fit<'a>(
    columns: &'a [QueryTableColumnV1],
    table_width_points: f64,
    fit: ColumnFit,
) -> Vec<Vec<&'a QueryTableColumnV1>> {
    let table_width_points = table_width_points - fit.fixed;
    let mut pages: Vec<Vec<&'a QueryTableColumnV1>> = Vec::new();
    let mut current_page: Vec<&'a QueryTableColumnV1> = Vec::new();
    let mut current_width = 0.0;

    for column in columns.iter().filter(|column| column.visible) {
        let column_width = normalized_column_width(column) + fit.per_column;
        let would_overflow =
            !current_page.is_empty() && current_width + column_width > table_width_points;

        if would_overflow {
            pages.push(current_page);
            current_page = Vec::new();
            current_width = 0.0;
        }

        current_width += column_width;
        current_page.push(column);
    }

    if !current_page.is_empty() {
        pages.push(current_page);
    }

    pages
}

/// Returns the number of horizontal pages a query table needs for the supplied width.
pub(crate) fn query_table_page_count(
    columns: &[QueryTableColumnV1],
    table_width_points: f64,
) -> usize {
    query_table_page_count_fit(columns, table_width_points, ColumnFit::NONE)
}

/// Returns the number of horizontal pages, counting border space.
pub(crate) fn query_table_page_count_fit(
    columns: &[QueryTableColumnV1],
    table_width_points: f64,
    fit: ColumnFit,
) -> usize {
    paginate_query_table_columns_fit(columns, table_width_points, fit)
        .len()
        .max(1)
}

/// Returns the number of vertical pages a query table needs for the supplied height.
pub(crate) fn query_table_row_page_count(rows: &[ResultRow], table_height_points: f64) -> usize {
    query_table_row_slice_count(rows.len(), table_height_points)
}

/// Returns the total number of pages a query table needs for the supplied width and height.
pub(crate) fn query_table_total_page_count(
    columns: &[QueryTableColumnV1],
    rows: &[ResultRow],
    table_width_points: f64,
    table_height_points: f64,
) -> usize {
    query_table_total_page_count_fit(columns, rows, table_width_points, table_height_points, ColumnFit::NONE)
}

/// Returns the total page count, counting border space.
pub(crate) fn query_table_total_page_count_fit(
    columns: &[QueryTableColumnV1],
    rows: &[ResultRow],
    table_width_points: f64,
    table_height_points: f64,
    fit: ColumnFit,
) -> usize {
    query_table_page_count_fit(columns, table_width_points, fit)
        .saturating_mul(query_table_row_page_count(rows, fit.rows_height(table_height_points)))
        .max(1)
}

/// Returns the total width consumed by a column slice in page points.
///
/// This helper is test-only and keeps the page-slice assertions aligned with
/// the same normalized column width logic used by the paginator.
#[cfg(test)]
pub(crate) fn query_table_page_slice_width(columns: &[&QueryTableColumnV1]) -> f64 {
    columns
        .iter()
        .map(|column| normalized_column_width(column))
        .sum()
}

/// Returns the rows assigned to one vertical page slice.
pub(crate) fn query_table_rows_for_page_slice(
    rows: &[ResultRow],
    table_height_points: f64,
    page_index: usize,
) -> &[ResultRow] {
    let rows_per_page = query_table_rows_per_page(table_height_points);
    let first = page_index.saturating_mul(rows_per_page).min(rows.len());
    &rows[first..first.saturating_add(rows_per_page).min(rows.len())]
}

/// Returns how many vertical page slices the rows take; a table without rows takes one.
pub(crate) fn query_table_row_slice_count(row_count: usize, table_height_points: f64) -> usize {
    row_count.div_ceil(query_table_rows_per_page(table_height_points)).max(1)
}

/// Returns the number of body rows that fit on one query-table page slice.
fn query_table_rows_per_page(table_height_points: f64) -> usize {
    let usable_height =
        (table_height_points - QUERY_TABLE_HEADER_HEIGHT_POINTS - QUERY_TABLE_FOOTER_HEIGHT_POINTS)
            .max(QUERY_TABLE_ROW_HEIGHT_POINTS);
    (usable_height / QUERY_TABLE_ROW_HEIGHT_POINTS)
        .floor()
        .max(1.0) as usize
}

/// Returns the width that should participate in page-slice pagination.
fn normalized_column_width(column: &QueryTableColumnV1) -> f64 {
    if column.width.is_finite() {
        column.width.max(MIN_COLUMN_WIDTH_POINTS)
    } else {
        MIN_COLUMN_WIDTH_POINTS
    }
}

/// Context for one slice of a query table that spans multiple page targets.
///
/// This context is used by query-table widgets that can overflow
/// across multiple physical page slices. It carries information about
/// which horizontal and vertical slice is being rendered.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub struct QueryTableSliceContextV1<'a> {
    /// Zero-based column slice index.
    pub column_slice_index: usize,
    /// Total number of column slices for this table.
    pub column_slice_count: usize,
    /// Zero-based row slice index.
    pub row_slice_index: usize,
    /// Total number of row slices for this table.
    pub row_slice_count: usize,
    /// Columns in this column slice.
    pub columns: Vec<&'a QueryTableColumnV1>,
    /// Rows in this row slice.
    pub rows: Vec<&'a ResultRow>,
}

/// Returns the query-table slice context for a given page index.
///
/// This helper resolves which column and row slice corresponds to the given
/// zero-based page index, combining horizontal and vertical pagination.
///
/// # Arguments
///
/// * `columns` - The query-table columns to paginate horizontally.
/// * `rows` - The query-table rows to paginate vertically.
/// * `table_width_points` - The total width available for the table.
/// * `table_height_points` - The total height available for the table.
/// * `page_index` - Zero-based page index to resolve.
///
/// # Returns
///
/// Returns `Some(QueryTableSliceContextV1)` when the page index is valid,
/// or `None` when the page index exceeds the available slice combinations.
#[cfg(test)]
pub fn query_table_slice_context_for_page_index<'a>(
    columns: &'a [QueryTableColumnV1],
    rows: &'a [ResultRow],
    table_width_points: f64,
    table_height_points: f64,
    page_index: usize,
) -> Option<QueryTableSliceContextV1<'a>> {
    let column_slices = paginate_query_table_columns(columns, table_width_points);

    let column_slice_count = column_slices.len();
    let row_slice_count = query_table_row_slice_count(rows.len(), table_height_points);

    if column_slice_count == 0 || row_slice_count == 0 {
        return None;
    }

    let total_slices = column_slice_count * row_slice_count;
    if page_index >= total_slices {
        return None;
    }

    let column_slice_index = page_index % column_slice_count;
    let row_slice_index = page_index / column_slice_count;

    Some(QueryTableSliceContextV1 {
        column_slice_index,
        column_slice_count,
        row_slice_index,
        row_slice_count,
        columns: column_slices[column_slice_index].clone(),
        rows: query_table_rows_for_page_slice(rows, table_height_points, row_slice_index).iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn taller_rows_leave_room_for_fewer_rows_per_page() {
        let rows: Vec<ResultRow> = (0..40).map(|_| ResultRow { values: Vec::new() }).collect();
        let height = QUERY_TABLE_HEADER_HEIGHT_POINTS + QUERY_TABLE_FOOTER_HEIGHT_POINTS + 180.0;
        let default_fit = ColumnFit { row_height: QUERY_TABLE_ROW_HEIGHT_POINTS, ..ColumnFit::NONE };
        let tall_fit = ColumnFit { row_height: 36.0, ..ColumnFit::NONE };
        assert_eq!(query_table_rows_for_page_slice(&rows, default_fit.rows_height(height), 0).len(), 10);
        assert_eq!(query_table_rows_for_page_slice(&rows, tall_fit.rows_height(height), 0).len(), 5);
    }

    use super::*;

    use crate::app_settings::TableTextStylePreference;
    use crate::export::pdf::render_page_render_plan_to_pdf_bytes;
    use crate::state::{
        ColumnValueTypeV1, CurrentQueryColumnV1, LengthV1, PageDefinitionV1, PageLayoutV1,
        PageObjectKindV1, PageObjectV1, QueryResult, QueryTableObjectV1, RectV1, ReportAssetsV1,
        ResultCell, ResultColumn, ResultRow, reconcile_query_table_columns,
        saved_query_table_column_from_current,
    };
    use crate::ui::workspace::page_layout::common::query_table_defaults::DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1;
    use crate::ui::workspace::page_layout::common::query_table_defaults::QueryTableTypographyV1;
    use crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan;
    use relm4::gtk::pango;

    /// Confirms row pagination creates additional pages when the table is tall.
    #[test]
    fn paginate_query_table_rows_creates_additional_pages_when_row_count_exceeds_available_height()
    {
        let rows = (0..8)
            .map(|index| ResultRow {
                values: vec![ResultCell::value(format!("row-{index}"))],
            })
            .collect::<Vec<_>>();

        let count = query_table_row_page_count(&rows, 80.0);
        assert!(count > 1);
        // Every row is on one page, in order, and there is nothing after the last page.
        let paged: Vec<ResultRow> =
            (0..count).flat_map(|page| query_table_rows_for_page_slice(&rows, 80.0, page).to_vec()).collect();
        assert_eq!(paged, rows);
        assert!((0..count).all(|page| !query_table_rows_for_page_slice(&rows, 80.0, page).is_empty()));
        assert!(query_table_rows_for_page_slice(&rows, 80.0, count).is_empty());
        assert_eq!(query_table_row_page_count(&[], 80.0), 1, "a table without rows has a page too");
    }

    /// Confirms total page counts combine horizontal and vertical pagination.
    #[test]
    fn border_widths_count_toward_whether_columns_fit() {
        let columns = vec![query_column("a", 100.0), query_column("b", 100.0)];
        // Two 100pt columns exactly fill 200pt without borders.
        assert_eq!(paginate_query_table_columns(&columns, 200.0).len(), 1);
        // A 1pt line after each column pushes the second one to the next page.
        let fit = ColumnFit { per_column: 1.0, fixed: 0.0, header_extra: 0.0, row_height: 0.0 };
        assert_eq!(paginate_query_table_columns_fit(&columns, 200.0, fit).len(), 2);
        // The outer border takes space once.
        let outer = ColumnFit { per_column: 0.0, fixed: 2.0, header_extra: 0.0, row_height: 0.0 };
        assert_eq!(paginate_query_table_columns_fit(&columns, 200.0, outer).len(), 2);
        assert_eq!(paginate_query_table_columns_fit(&columns, 202.0, outer).len(), 1);
    }

    #[test]
    fn query_table_total_page_count_combines_column_and_row_slices() {
        let columns = vec![query_column("a", 100.0), query_column("b", 100.0)];
        let rows = (0..5)
            .map(|index| ResultRow {
                values: vec![
                    ResultCell::value(format!("row-{index}-a")),
                    ResultCell::value(format!("row-{index}-b")),
                ],
            })
            .collect::<Vec<_>>();

        assert_eq!(
            query_table_total_page_count(&columns, &rows, 140.0, 90.0),
            4
        );
    }

    /// Confirms stable columns keep their order while new results are appended to the right.
    #[test]
    fn paginate_query_table_columns_keeps_stable_columns_before_new_columns() {
        let saved_stable_a = saved_query_table_column_from_current(&CurrentQueryColumnV1::new(
            Some("stable-a".to_string()),
            "Alpha".to_string(),
            0,
            ColumnValueTypeV1::Unknown,
        ));
        let saved_stable_b = saved_query_table_column_from_current(&CurrentQueryColumnV1::new(
            Some("stable-b".to_string()),
            "Beta".to_string(),
            1,
            ColumnValueTypeV1::Unknown,
        ));
        let saved_columns = vec![saved_stable_a, saved_stable_b];
        let current_columns = vec![
            CurrentQueryColumnV1::new(
                Some("stable-a".to_string()),
                "Alpha".to_string(),
                0,
                ColumnValueTypeV1::Unknown,
            ),
            CurrentQueryColumnV1::new(
                Some("stable-b".to_string()),
                "Beta".to_string(),
                1,
                ColumnValueTypeV1::Unknown,
            ),
            CurrentQueryColumnV1::new(
                Some("new-c".to_string()),
                "Gamma".to_string(),
                2,
                ColumnValueTypeV1::Unknown,
            ),
        ];

        let reconciled = reconcile_query_table_columns(&saved_columns, &current_columns);

        assert_eq!(
            reconciled
                .iter()
                .map(|column| column.id.as_str())
                .collect::<Vec<_>>(),
            vec!["source:stable-a", "source:stable-b", "source:new-c"]
        );
        assert_eq!(reconciled[2].last_seen_index, Some(2));
    }

    /// Confirms preview and PDF output use the same query-table slices and page order.
    #[test]
    fn preview_and_pdf_use_the_same_query_table_page_slices() {
        let mut layout = PageLayoutV1 {
            page_definitions: vec![PageDefinitionV1::new_default(
                "page-1".to_string(),
                "Page 1".to_string(),
            )],
            ..PageLayoutV1::default()
        };

        let columns = vec![
            query_column("a", 120.0),
            query_column("b", 120.0),
            query_column("c", 120.0),
        ];
        let mut table = crate::state::QueryTableObjectV1::new();
        table.columns = columns.clone();
        layout.objects.push(PageObjectV1::new(
            "table".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(240.0),
                LengthV1::points(100.0),
            ),
            PageObjectKindV1::QueryTable(crate::state::QueryTableFrameObjectV1 {
                query_id: "2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string(),
                table,
            }),
        ));

        let assets = ReportAssetsV1::default();
        let query_result = query_result();
        let query_names = vec![String::from("2d0040ad-214e-54bf-88ef-80c9f0c84ebd")];
        let query_results = [Some(&query_result)];
        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Sample Report",
            &query_names,
            &layout,
            &assets,
            &attachments,
            None,
            &query_results,
        )
        .unwrap();

        assert_eq!(plan.pages.len(), 4);
        assert_eq!(plan.pages[0].label, "Page 1");
        assert_eq!(plan.pages[1].label, "Page 1 - Continuation 2");
        assert_eq!(plan.pages[2].label, "Page 1 - Continuation 3");
        assert_eq!(plan.pages[3].label, "Page 1 - Continuation 4");
        assert_eq!(plan.pages[0].widgets[0].page_count, 4);
        assert_eq!(plan.pages[0].widgets[0].page_index, 0);
        assert_eq!(plan.pages[3].widgets[0].page_index, 3);
        assert_eq!(
            query_table_total_page_count(&columns, &query_result.rows, 240.0, 100.0),
            4
        );

        let pango_context = pango::Context::new();
        let pdf_bytes = render_page_render_plan_to_pdf_bytes(&plan, &pango_context).unwrap();

        assert_eq!(
            crate::ui::workspace::page_layout::renderer::cairo_draw::pdf_page_count(&pdf_bytes),
            plan.pages.len()
        );
    }

    /// Confirms query-table columns remain in source order and hidden ones are skipped.
    #[test]
    fn paginate_query_table_columns_keeps_visible_columns_in_source_order() {
        let mut hidden = query_column("hidden", 60.0);
        hidden.visible = false;
        let columns = vec![
            query_column("a", 40.0),
            hidden,
            query_column("b", 50.0),
            query_column("c", 60.0),
        ];

        let pages = paginate_query_table_columns(&columns, 500.0);

        assert_eq!(pages.len(), 1);
        assert_eq!(
            pages[0]
                .iter()
                .map(|column| column.id.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b", "c"]
        );
        assert!(pages[0].iter().all(|column| column.visible));
    }

    /// Confirms columns move to the next page when the current slice runs out of room.
    #[test]
    fn paginate_query_table_columns_moves_following_columns_to_the_next_page_when_space_runs_out() {
        let columns = vec![
            query_column("a", 100.0),
            query_column("b", 120.0),
            query_column("c", 140.0),
        ];

        let pages = paginate_query_table_columns(&columns, 230.0);

        assert_eq!(pages.len(), 2);
        assert_eq!(
            pages[0]
                .iter()
                .map(|column| column.id.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b"]
        );
        assert_eq!(
            pages[1]
                .iter()
                .map(|column| column.id.as_str())
                .collect::<Vec<_>>(),
            vec!["c"]
        );
        assert_eq!(query_table_page_slice_width(&pages[0]), 220.0);
    }

    /// Confirms narrowing an early column can pull later columns onto the same page.
    #[test]
    fn paginate_query_table_columns_shifts_columns_left_when_width_is_reduced() {
        let mut columns = vec![
            query_column("a", 180.0),
            query_column("b", 120.0),
            query_column("c", 90.0),
            query_column("d", 90.0),
        ];

        let original = paginate_query_table_columns(&columns, 300.0);
        assert_eq!(
            original
                .iter()
                .map(|page| page
                    .iter()
                    .map(|column| column.id.as_str())
                    .collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            vec![vec!["a", "b"], vec!["c", "d"]]
        );

        columns[0].width = 90.0;
        let shifted = paginate_query_table_columns(&columns, 300.0);

        assert_eq!(
            shifted
                .iter()
                .map(|page| page
                    .iter()
                    .map(|column| column.id.as_str())
                    .collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            vec![vec!["a", "b", "c"], vec!["d"]]
        );
    }

    /// Confirms label edits do not break the stable saved column identity.
    #[test]
    fn query_table_column_identity_survives_label_edits() {
        let mut column = crate::state::QueryTableColumnV1::field(
            "sales-0".to_string(),
            "sales".to_string(),
            "Sales".to_string(),
        );
        column.label = "Total Sales".to_string();
        column.width = 144.0;
        column.visible = false;

        assert_eq!(column.id, "sales-0");
        assert_eq!(column.label, "Total Sales");
        assert_eq!(column.width, 144.0);
        assert!(!column.visible);
        assert_eq!(column.header_style, TableTextStylePreference::default());
        assert_eq!(column.body_style, TableTextStylePreference::default());
    }

    /// Confirms hidden query-table columns are not included in rendered page slices.
    #[test]
    fn query_table_hidden_columns_do_not_appear_in_the_render_plan() {
        let mut hidden = query_column("hidden", 60.0);
        hidden.visible = false;
        let columns = vec![
            query_column("visible-a", 60.0),
            hidden,
            query_column("visible-b", 60.0),
        ];

        let pages = paginate_query_table_columns(&columns, 500.0);

        assert_eq!(pages.len(), 1);
        assert_eq!(
            pages[0]
                .iter()
                .map(|column| column.id.as_str())
                .collect::<Vec<_>>(),
            vec!["visible-a", "visible-b"]
        );
    }

    /// Confirms widening an early column can push later columns onto the next page slice.
    #[test]
    fn query_table_column_resizing_moves_later_columns_to_the_right_when_needed() {
        let mut columns = vec![
            query_column("a", 100.0),
            query_column("b", 100.0),
            query_column("c", 100.0),
        ];

        let original = paginate_query_table_columns(&columns, 210.0);
        assert_eq!(
            original
                .iter()
                .map(|page| page
                    .iter()
                    .map(|column| column.id.as_str())
                    .collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            vec![vec!["a", "b"], vec!["c"]]
        );

        columns[0].width = 160.0;
        let shifted = paginate_query_table_columns(&columns, 210.0);
        assert_eq!(
            shifted
                .iter()
                .map(|page| page
                    .iter()
                    .map(|column| column.id.as_str())
                    .collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            vec![vec!["a"], vec!["b", "c"]]
        );
    }

    /// Confirms the widest-text helper uses measured width, not character count.
    #[test]
    fn widest_text_and_width_prefers_the_widest_measured_value() {
        let values = vec!["Header", "iiiiii", "WWW", "Tail"];
        let widest = widest_text_and_width(&values, |text| match text {
            "Header" => 18.0,
            "iiiiii" => 24.0,
            "WWW" => 30.0,
            "Tail" => 14.0,
            _ => 0.0,
        })
        .expect("The helper should return the widest string from a non-empty set.");

        assert_eq!(widest.0, "WWW");
        assert_eq!(widest.1, 30.0);
    }

    /// Confirms the column-width helper adds padding and enforces a minimum width.
    #[test]
    fn required_query_table_column_width_adds_padding_and_respects_minimum_width() {
        assert_eq!(
            required_query_table_column_width(20.0, 10.0, 40.0),
            40.0,
            "The reserved width should not shrink below the configured minimum."
        );
        assert_eq!(
            required_query_table_column_width(32.0, 12.0, 20.0),
            44.0,
            "The reserved width should include the requested padding when the text is wider."
        );
    }

    fn query_column(id: &str, width: f64) -> crate::state::QueryTableColumnV1 {
        let mut column = crate::state::QueryTableColumnV1::field(
            id.to_string(),
            format!("field-{id}"),
            format!("Field {id}"),
        );
        column.width = width;
        column
    }

    /// Confirms the helper returns exactly one candidate vector per visible column.
    #[test]
    fn query_table_column_text_candidates_returns_one_list_per_visible_column() {
        let mut column_a = query_column("a", 100.0);
        column_a.last_seen_index = Some(0);
        let mut column_b = query_column("b", 100.0);
        column_b.last_seen_index = Some(1);
        let columns = vec![column_a, column_b];
        let rows = vec![
            ResultRow {
                values: vec![
                    ResultCell::value("row1-a".to_string()),
                    ResultCell::value("row1-b".to_string()),
                ],
            },
            ResultRow {
                values: vec![
                    ResultCell::value("row2-a".to_string()),
                    ResultCell::value("row2-b".to_string()),
                ],
            },
        ];

        let candidates = query_table_column_text_candidates(&columns, &rows);

        assert_eq!(
            candidates.len(),
            2,
            "Should have one candidate list per visible column."
        );
        assert_eq!(
            candidates[0].len(),
            3,
            "First column should have header + 2 rows."
        );
        assert_eq!(
            candidates[1].len(),
            3,
            "Second column should have header + 2 rows."
        );
    }

    /// Confirms the helper includes headers and visible cells.
    #[test]
    fn query_table_column_text_candidates_includes_headers_and_visible_cells() {
        let mut column_a = query_column("a", 100.0);
        column_a.last_seen_index = Some(0);
        let mut column_b = query_column("b", 100.0);
        column_b.last_seen_index = Some(1);
        let columns = vec![column_a, column_b];
        let rows = vec![ResultRow {
            values: vec![
                ResultCell::value("row1-a".to_string()),
                ResultCell::value("row1-b".to_string()),
            ],
        }];

        let candidates = query_table_column_text_candidates(&columns, &rows);

        assert_eq!(
            candidates[0][0], "Field a",
            "First candidate should be header."
        );
        assert_eq!(
            candidates[0][1], "row1-a",
            "Second candidate should be first row value."
        );
        assert_eq!(
            candidates[1][0], "Field b",
            "Second column header should be correct."
        );
        assert_eq!(
            candidates[1][1], "row1-b",
            "Second column first row should be correct."
        );
    }

    /// Confirms the helper prefers measured width over character count.
    #[test]
    fn query_table_column_widths_prefer_the_measured_widest_string_over_the_longest_string() {
        let mut column = query_column("a", 100.0);
        column.last_seen_index = Some(0);
        let columns = vec![column];
        let rows = vec![ResultRow {
            values: vec![
                ResultCell::value("WWWWWWWWWW".to_string()),
                ResultCell::value("X".to_string()),
            ],
        }];

        // Simulate a monospace font where W is wider than X
        let measure_width = |text: &str| (text.len() as f64) * 10.0;

        let widths = query_table_column_widths(&columns, &rows, measure_width, 10.0, 50.0);

        assert_eq!(widths.len(), 1, "Should have one width per visible column.");
        assert_eq!(widths[0], 110.0, "W*10 + padding should win over X header.");
    }

    /// Confirms the helper adds padding and respects the minimum width.
    #[test]
    fn query_table_column_widths_add_padding_and_respect_the_minimum_width() {
        let mut column = query_column("a", 100.0);
        column.last_seen_index = Some(0);
        let columns = vec![column];
        let rows = vec![ResultRow {
            values: vec![
                ResultCell::value("Header".to_string()),
                ResultCell::value("A".to_string()),
            ],
        }];

        // Measure: Field a = 70, Header = 60, A = 10
        let measure_width = |text: &str| (text.len() as f64) * 10.0;

        let widths = query_table_column_widths(&columns, &rows, measure_width, 20.0, 50.0);

        assert_eq!(widths.len(), 1, "Should have one width per visible column.");
        assert_eq!(
            widths[0], 90.0,
            "Field a (70) + padding (20) should be the result."
        );
    }

    /// Confirms the shared typography defaults stay hard-coded and deterministic.
    #[test]
    fn default_query_table_typography_values_are_hard_coded() {
        assert_eq!(
            DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1,
            QueryTableTypographyV1 {
                header_font_size_points: 14.0,
                body_font_size_points: 10.0,
                row_padding_points: 4.0,
                column_padding_points: 10.0,
                minimum_column_width_points: 50.0,
            }
        );
    }

    /// Confirms the shared measurement helper uses the supplied typography values.
    #[test]
    fn measure_query_table_column_widths_uses_the_shared_typography_defaults() {
        let mut column = query_column("alpha", 0.0);
        column.last_seen_index = Some(0);
        let columns = vec![column];
        let result = crate::state::QueryResult {
            columns: vec![crate::state::ResultColumn::new("alpha".to_string(), None)],
            rows: vec![ResultRow {
                values: vec![ResultCell::value("long body value".to_string())],
            }].into(),
            row_count: 1,
        };

        let widths = measure_query_table_column_widths(
            &columns,
            &result,
            &crate::formatting::FormatSettings::default(),
            &DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1,
            |text, font_size| f64::from(text.chars().count() as u32) * font_size,
        );

        assert_eq!(widths.len(), 1);
        assert!(widths[0] >= DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1.minimum_column_width_points);
    }

    /// Confirms the helper writes measured widths back into the saved table model.
    #[test]
    fn apply_query_table_column_widths_updates_visible_columns_in_order() {
        let mut table = QueryTableObjectV1 {
header_height:  crate::state::DEFAULT_TABLE_HEADER_HEIGHT_POINTS, row_height: crate::state::DEFAULT_TABLE_ROW_HEIGHT_POINTS,
borders: Default::default(), background_color: None,
            columns: vec![query_column("a", 10.0), query_column("b", 20.0)],
        };

        apply_query_table_column_widths(&mut table, vec![120.0, 180.0]);

        assert_eq!(table.columns[0].width, 120.0);
        assert_eq!(table.columns[1].width, 180.0);
    }

    /// Builds a compact query result fixture for pagination and body rendering tests.
    fn query_result() -> QueryResult {
        QueryResult {
            columns: vec![
                ResultColumn::new("left".to_string(), None),
                ResultColumn::new("right".to_string(), None),
            ],
            rows: (0..5)
                .map(|index| ResultRow {
                    values: vec![
                        ResultCell::value(format!("row-{index}-left")),
                        ResultCell::value(format!("row-{index}-right")),
                    ],
                })
                .collect(),
            row_count: 5,
        }
    }

    /// Confirms the helper maps a valid page index to the correct column and row slice.
    #[test]
    fn query_table_slice_context_for_page_index_resolves_column_and_row_slices() {
        let columns = vec![
            query_column("a", 100.0),
            query_column("b", 100.0),
            query_column("c", 100.0),
        ];
        let rows = (0..6)
            .map(|index| ResultRow {
                values: vec![
                    ResultCell::value(format!("row-{index}-a")),
                    ResultCell::value(format!("row-{index}-b")),
                ],
            })
            .collect::<Vec<_>>();

        // 2 column slices (100+100 fits, 100 goes to next page) x 2 row slices (6 rows / 3 per page) = 4 total pages
        let context =
            query_table_slice_context_for_page_index(&columns, &rows, 200.0, 100.0, 0).unwrap();

        assert_eq!(context.column_slice_index, 0);
        assert_eq!(context.row_slice_index, 0);
        assert_eq!(context.column_slice_count, 2);
        assert_eq!(context.row_slice_count, 2);
        assert_eq!(context.columns.len(), 2);
        assert_eq!(context.rows.len(), 3);

        let context =
            query_table_slice_context_for_page_index(&columns, &rows, 200.0, 100.0, 1).unwrap();

        assert_eq!(context.column_slice_index, 1);
        assert_eq!(context.row_slice_index, 0);
        assert_eq!(context.columns.len(), 1);

        let context =
            query_table_slice_context_for_page_index(&columns, &rows, 200.0, 100.0, 2).unwrap();

        assert_eq!(context.column_slice_index, 0);
        assert_eq!(context.row_slice_index, 1);
        assert_eq!(context.rows.len(), 3);
    }

    /// Confirms the helper reports the total number of column and row slices.
    #[test]
    fn query_table_slice_context_for_page_index_reports_the_column_and_row_slice_counts() {
        let columns = vec![
            query_column("a", 100.0),
            query_column("b", 100.0),
            query_column("c", 100.0),
        ];
        let rows = (0..9)
            .map(|index| ResultRow {
                values: vec![
                    ResultCell::value(format!("row-{index}-a")),
                    ResultCell::value(format!("row-{index}-b")),
                ],
            })
            .collect::<Vec<_>>();

        // 2 column slices x 3 row slices (9 rows / 3 per page) = 6 total pages
        let context =
            query_table_slice_context_for_page_index(&columns, &rows, 200.0, 100.0, 0).unwrap();

        assert_eq!(context.column_slice_count, 2);
        assert_eq!(context.row_slice_count, 3);
    }

    /// Confirms the helper returns None for out-of-range page indexes.
    #[test]
    fn query_table_slice_context_for_page_index_returns_none_for_out_of_range_page_indexes() {
        let columns = vec![query_column("a", 100.0)];
        let rows = (0..2)
            .map(|index| ResultRow {
                values: vec![ResultCell::value(format!("row-{index}-a"))],
            })
            .collect::<Vec<_>>();

        // 1 column slice x 1 row slice = 1 total page (rows.chunks creates at least 1 chunk)
        let context = query_table_slice_context_for_page_index(&columns, &rows, 200.0, 100.0, 0);
        assert!(context.is_some());

        let context = query_table_slice_context_for_page_index(&columns, &rows, 200.0, 100.0, 1);
        assert!(context.is_none());

        let context = query_table_slice_context_for_page_index(&columns, &rows, 200.0, 100.0, 10);
        assert!(context.is_none());
    }
}
