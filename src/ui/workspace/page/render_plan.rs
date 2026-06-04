use std::collections::HashMap;
use std::path::PathBuf;

use crate::state::{
    PageLayoutV1, PageObjectKindV1, PageObjectV1, PageSetupV1, QueryResult, QueryTableColumnV1,
    RectV1, ReportAttachmentsV1, ReportAssetsV1, ResultRow, length_to_points,
};

/// Height of the query-table header row in page points.
pub(crate) const QUERY_TABLE_HEADER_HEIGHT_POINTS: f64 = 20.0;
/// Height reserved for the query-table footer label in page points.
pub(crate) const QUERY_TABLE_FOOTER_HEIGHT_POINTS: f64 = 16.0;
/// Height of one query-table body row in page points.
pub(crate) const QUERY_TABLE_ROW_HEIGHT_POINTS: f64 = 18.0;

/// Shared print-oriented page composition used by preview and PDF export.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PageRenderPlanV1 {
    /// Title of the report being rendered.
    pub(crate) report_title: String,
    /// Embedded image assets available to image widgets during rendering.
    pub(crate) assets: ReportAssetsV1,
    /// Embedded attachments available to image widgets during rendering.
    pub(crate) attachments: ReportAttachmentsV1,
    /// Report file path used to resolve relative linked images.
    pub(crate) report_file_path: Option<PathBuf>,
    /// Live query results keyed by query name for query-table body rendering.
    pub(crate) query_results_by_query_name: HashMap<String, QueryResult>,
    /// Derived pages in the same order the report should render or print.
    pub(crate) pages: Vec<PageRenderPageV1>,
}

/// One rendered page in the derived print layout.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PageRenderPageV1 {
    /// Stable source page definition ID.
    pub(crate) page_id: String,
    /// Zero-based page index in the derived plan.
    pub(crate) page_index: usize,
    /// Role of this page within a horizontal continuation sequence.
    pub(crate) role: PageRenderPageRoleV1,
    /// User-visible label used by the editor and preview UI.
    pub(crate) label: String,
    /// Page setup used to determine paper size and margins.
    pub(crate) page_setup: PageSetupV1,
    /// Widgets rendered onto this page.
    pub(crate) widgets: Vec<PageRenderWidgetV1>,
}

/// Identifies whether a derived page is the first page or a continuation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageRenderPageRoleV1 {
    /// The first page in a page sequence.
    Primary,
    /// Any additional page in a page sequence.
    Continuation,
}

/// One widget captured for print-oriented rendering.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PageRenderWidgetV1 {
    /// Stable source object ID.
    pub(crate) object_id: String,
    /// Z-order used to keep rendering stable.
    pub(crate) z_index: i32,
    /// Widget kind used by the renderer.
    pub(crate) kind: PageRenderWidgetKindV1,
    /// Render bounds in page coordinates.
    pub(crate) bounds: RectV1,
    /// Whether the widget can be edited on this page.
    pub(crate) editable: bool,
    /// Original object payload needed by the downstream renderer.
    pub(crate) source: PageObjectKindV1,
    /// Total number of pages this widget spans horizontally.
    pub(crate) page_count: usize,
    /// Zero-based page index within the widget's horizontal sequence.
    pub(crate) page_index: usize,
}

/// Identifies the kind of widget that should be rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageRenderWidgetKindV1 {
    /// Text frame object.
    TextFrame,
    /// Current-date object.
    CurrentDate,
    /// Line object.
    Line,
    /// Image frame object.
    ImageFrame,
    /// Query table object.
    QueryTable,
}

/// Human-readable error for render-plan derivation and validation failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PageRenderError {
    /// Human-readable message describing the render-plan failure.
    pub(crate) message: String,
}

impl PageRenderError {
    /// Creates a new render-plan error with the supplied message.
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Derives the shared page render plan from the persisted page layout.
pub(crate) fn derive_page_render_plan(
    report_title: &str,
    query_names: &[String],
    page_layout: &PageLayoutV1,
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&std::path::Path>,
    query_results: &[Option<&QueryResult>],
) -> Result<PageRenderPlanV1, PageRenderError> {
    let query_names = if query_names.is_empty() {
        vec![crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string()]
    } else {
        query_names.to_vec()
    };
    let query_results_by_query_name = query_names
        .iter()
        .enumerate()
        .filter_map(|(index, query_name)| {
            query_results
                .get(index)
                .and_then(|result| *result)
                .cloned()
                .map(|result| (query_name.clone(), result))
        })
        .collect::<HashMap<_, _>>();

    let pages = page_layout
        .page_definitions
        .iter()
        .enumerate()
        .map(|(page_index, page)| {
            let widgets = page_layout
                .objects
                .iter()
                .filter(|object| object.page_id == page.id && object.visible)
                .map(|object| render_widget_from_object(object, &query_results_by_query_name))
                .collect::<Vec<_>>();
            let page_count = widgets
                .iter()
                .map(|widget| widget.page_count.max(1))
                .max()
                .unwrap_or(1);

            let base_label = if page.name.trim().is_empty() {
                fallback_page_label(report_title, page_index)
            } else {
                page.name.clone()
            };

            let mut derived_pages = Vec::new();
            for continuation_index in 0..page_count {
                let mut page_widgets = widgets
                    .iter()
                    .filter(|widget| continuation_index < widget.page_count)
                    .cloned()
                    .map(|mut widget| {
                        widget.page_index = continuation_index;
                        widget.editable = widget.editable && continuation_index < widget.page_count;
                        widget
                    })
                    .collect::<Vec<_>>();
                page_widgets.sort_by(|left, right| {
                    left.source_order_key()
                        .cmp(&right.source_order_key())
                        .then_with(|| left.object_id.cmp(&right.object_id))
                });

                let label = if continuation_index == 0 {
                    base_label.clone()
                } else {
                    format!("{base_label} - Continuation {}", continuation_index + 1)
                };

                derived_pages.push(PageRenderPageV1 {
                    page_id: page.id.clone(),
                    page_index: page_index + continuation_index,
                    role: if continuation_index == 0 {
                        PageRenderPageRoleV1::Primary
                    } else {
                        PageRenderPageRoleV1::Continuation
                    },
                    label,
                    page_setup: page_layout.page_setup.clone(),
                    widgets: page_widgets,
                });
            }

            Ok(derived_pages)
        })
        .collect::<Result<Vec<_>, PageRenderError>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();

    Ok(PageRenderPlanV1 {
        report_title: report_title.to_string(),
        assets: assets.clone(),
        attachments: attachments.clone(),
        report_file_path: report_file_path.map(PathBuf::from),
        query_results_by_query_name,
        pages,
    })
}

/// Returns the derived render-plan page slice.
pub(crate) fn render_plan_pages(plan: &PageRenderPlanV1) -> &[PageRenderPageV1] {
    &plan.pages
}

/// Slices visible query-table columns into the pages they fit on.
pub(crate) fn paginate_query_table_columns<'a>(
    columns: &'a [QueryTableColumnV1],
    table_width_points: f64,
) -> Vec<Vec<&'a QueryTableColumnV1>> {
    let mut pages: Vec<Vec<&'a QueryTableColumnV1>> = Vec::new();
    let mut current_page: Vec<&'a QueryTableColumnV1> = Vec::new();
    let mut current_width = 0.0;

    for column in columns.iter().filter(|column| column.visible) {
        let column_width = normalized_column_width(column);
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
pub(crate) fn query_table_page_count(columns: &[QueryTableColumnV1], table_width_points: f64) -> usize {
    let page_count = paginate_query_table_columns(columns, table_width_points).len();
    page_count.max(1)
}

/// Returns the number of vertical pages a query table needs for the supplied height.
pub(crate) fn query_table_row_page_count(rows: &[ResultRow], table_height_points: f64) -> usize {
    let page_count = paginate_query_table_rows(rows, table_height_points).len();
    page_count.max(1)
}

/// Returns the total number of pages a query table needs for the supplied width and height.
pub(crate) fn query_table_total_page_count(
    columns: &[QueryTableColumnV1],
    rows: &[ResultRow],
    table_width_points: f64,
    table_height_points: f64,
) -> usize {
    query_table_page_count(columns, table_width_points)
        .saturating_mul(query_table_row_page_count(rows, table_height_points))
        .max(1)
}

/// Returns the total width consumed by a column slice in page points.
pub(crate) fn query_table_page_slice_width(columns: &[&QueryTableColumnV1]) -> f64 {
    columns.iter().map(|column| normalized_column_width(column)).sum()
}

/// Returns one page slice from a paginated query-table column set.
pub(crate) fn query_table_columns_for_page_slice<'a>(
    columns: &'a [QueryTableColumnV1],
    table_width_points: f64,
    page_index: usize,
) -> Vec<&'a QueryTableColumnV1> {
    paginate_query_table_columns(columns, table_width_points)
        .into_iter()
        .nth(page_index)
        .unwrap_or_default()
}

/// Returns the rows assigned to one vertical page slice.
pub(crate) fn query_table_rows_for_page_slice<'a>(
    rows: &'a [ResultRow],
    table_height_points: f64,
    page_index: usize,
) -> Vec<&'a ResultRow> {
    paginate_query_table_rows(rows, table_height_points)
        .into_iter()
        .nth(page_index)
        .unwrap_or_default()
}

/// Slices visible query-table rows into the pages they fit on.
pub(crate) fn paginate_query_table_rows<'a>(
    rows: &'a [ResultRow],
    table_height_points: f64,
) -> Vec<Vec<&'a ResultRow>> {
    let rows_per_page = query_table_rows_per_page(table_height_points);
    if rows.is_empty() {
        return vec![Vec::new()];
    }

    rows.chunks(rows_per_page)
        .map(|chunk| chunk.iter().collect::<Vec<_>>())
        .collect()
}

/// Returns a display label for a page when the saved page name is blank.
fn fallback_page_label(report_title: &str, page_index: usize) -> String {
    if report_title.trim().is_empty() {
        format!("Page {}", page_index + 1)
    } else {
        format!("{report_title} - Page {}", page_index + 1)
    }
}

/// Returns the width that should participate in page-slice pagination.
fn normalized_column_width(column: &QueryTableColumnV1) -> f64 {
    if column.width.is_finite() {
        column.width.max(1.0)
    } else {
        1.0
    }
}

/// Returns the number of body rows that fit on one query-table page slice.
fn query_table_rows_per_page(table_height_points: f64) -> usize {
    let usable_height = (table_height_points
        - QUERY_TABLE_HEADER_HEIGHT_POINTS
        - QUERY_TABLE_FOOTER_HEIGHT_POINTS)
        .max(QUERY_TABLE_ROW_HEIGHT_POINTS);
    (usable_height / QUERY_TABLE_ROW_HEIGHT_POINTS).floor().max(1.0) as usize
}

/// Builds one derived widget record from one saved page object.
fn render_widget_from_object(
    object: &PageObjectV1,
    query_results_by_query_name: &HashMap<String, QueryResult>,
) -> PageRenderWidgetV1 {
    let page_count = match &object.kind {
        PageObjectKindV1::QueryTable(table) => query_table_total_page_count(
            &table.table.columns,
            query_results_by_query_name
                .get(&table.query_name)
                .map(|result| result.rows.as_slice())
                .unwrap_or_default(),
            length_to_points(object.top_left_rect().width),
            length_to_points(object.top_left_rect().height),
        ),
        _ => 1,
    };
    PageRenderWidgetV1 {
        object_id: object.id.clone(),
        z_index: object.z_index,
        kind: widget_kind_from_object(object),
        bounds: object.top_left_rect(),
        editable: !object.locked,
        source: object.kind.clone(),
        page_count,
        page_index: 0,
    }
}

/// Converts the stored object kind into a render-plan widget kind.
fn widget_kind_from_object(object: &PageObjectV1) -> PageRenderWidgetKindV1 {
    match &object.kind {
        PageObjectKindV1::TextFrame(_) => PageRenderWidgetKindV1::TextFrame,
        PageObjectKindV1::CurrentDate(_) => PageRenderWidgetKindV1::CurrentDate,
        PageObjectKindV1::Line(_) => PageRenderWidgetKindV1::Line,
        PageObjectKindV1::ImageFrame(_) => PageRenderWidgetKindV1::ImageFrame,
        PageObjectKindV1::QueryTable(_) => PageRenderWidgetKindV1::QueryTable,
    }
}

impl PageRenderWidgetV1 {
    /// Returns the deterministic sort key used to keep rendered widgets stable.
    fn source_order_key(&self) -> (i32, &str) {
        (self.z_index, &self.object_id)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        derive_page_render_plan, paginate_query_table_columns, paginate_query_table_rows,
        query_table_page_slice_width, query_table_row_page_count, query_table_total_page_count,
        render_plan_pages, PageRenderPageRoleV1, PageRenderWidgetKindV1,
    };
    use crate::export::pdf::render_page_render_plan_to_pdf_bytes;
    use crate::state::{
        ColumnValueTypeV1, CurrentQueryColumnV1, LengthV1, PageDefinitionV1, PageLayoutV1,
        PageObjectKindV1, PageObjectV1, QueryResult, RectV1, ReportAssetsV1, ResultCell,
        ResultColumn, ResultRow, TextFrameObjectV1, TextRunV1, saved_query_table_column_from_current,
        reconcile_query_table_columns,
    };
    /// Confirms render-plan derivation preserves page order and page IDs.
    #[test]
    fn derive_page_render_plan_preserves_page_order_and_page_ids() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![
            PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string()),
            PageDefinitionV1::new_default("page-2".to_string(), "Page 2".to_string()),
        ];
        let assets = ReportAssetsV1::default();

        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Sample Report",
            &[],
            &layout,
            &assets,
            &attachments,
            None,
            &[],
        )
        .unwrap();

        let pages = render_plan_pages(&plan);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].page_id, "page-1");
        assert_eq!(pages[1].page_id, "page-2");
        assert_eq!(pages[0].role, PageRenderPageRoleV1::Primary);
        assert_eq!(pages[1].role, PageRenderPageRoleV1::Primary);
    }

    /// Confirms widget ordering stays deterministic by render order and ID.
    #[test]
    fn derive_page_render_plan_preserves_object_ids_and_z_order() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        )];

        let mut low = PageObjectV1::new(
            "b".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(10.0),
                LengthV1::points(10.0),
                LengthV1::points(100.0),
                LengthV1::points(30.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "low".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        );
        low.z_index = 1;

        let mut high = PageObjectV1::new(
            "a".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(10.0),
                LengthV1::points(50.0),
                LengthV1::points(100.0),
                LengthV1::points(30.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "high".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        );
        high.z_index = 2;

        let mut same_z = PageObjectV1::new(
            "c".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(10.0),
                LengthV1::points(90.0),
                LengthV1::points(100.0),
                LengthV1::points(30.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "same".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        );
        same_z.z_index = 2;

        layout.objects = vec![low, high, same_z];
        let assets = ReportAssetsV1::default();

        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Sample Report",
            &[],
            &layout,
            &assets,
            &attachments,
            None,
            &[],
        )
        .unwrap();
        let widgets = &render_plan_pages(&plan)[0].widgets;

        assert_eq!(widgets.len(), 3);
        assert_eq!(widgets[0].object_id, "b");
        assert_eq!(widgets[1].object_id, "a");
        assert_eq!(widgets[2].object_id, "c");
        assert_eq!(widgets[0].kind, PageRenderWidgetKindV1::TextFrame);
        assert_eq!(widgets[1].kind, PageRenderWidgetKindV1::TextFrame);
        assert_eq!(widgets[2].kind, PageRenderWidgetKindV1::TextFrame);
    }

    /// Confirms the render-plan page slice helper returns the same order each time.
    #[test]
    fn render_plan_pages_returns_the_same_page_slice_order_every_time() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        )];
        layout.objects.push(PageObjectV1::new(
            "object-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(50.0),
                LengthV1::points(20.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("table".to_string())),
        ));
        let assets = ReportAssetsV1::default();

        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Sample Report",
            &[],
            &layout,
            &assets,
            &attachments,
            None,
            &[],
        )
        .unwrap();
        let first = render_plan_pages(&plan);
        let second = render_plan_pages(&plan);

        assert_eq!(first.len(), second.len());
        assert_eq!(first[0].page_id, second[0].page_id);
        assert_eq!(first[0].role, second[0].role);
    }

    /// Confirms the preview grid and PDF output use the same derived page order.
    #[test]
    fn preview_grid_uses_the_same_render_plan_page_order_as_pdf_output() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![
            PageDefinitionV1::new_default("page-1".to_string(), "Alpha".to_string()),
            PageDefinitionV1::new_default("page-2".to_string(), "Beta".to_string()),
        ];
        layout.objects.push(PageObjectV1::new(
            "object-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(120.0),
                LengthV1::points(20.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("alpha".to_string())),
        ));
        layout.objects.push(PageObjectV1::new(
            "object-2".to_string(),
            "page-2".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(120.0),
                LengthV1::points(20.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("beta".to_string())),
        ));
        let assets = ReportAssetsV1::default();

        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Sample Report",
            &[],
            &layout,
            &assets,
            &attachments,
            None,
            &[],
        )
        .unwrap();
        let pdf_bytes = render_page_render_plan_to_pdf_bytes(&plan).unwrap();
        let pdf_text = String::from_utf8_lossy(&pdf_bytes);
        let first_label_index = pdf_text.find(&plan.pages[0].label).unwrap();
        let second_label_index = pdf_text.find(&plan.pages[1].label).unwrap();

        assert_eq!(render_plan_pages(&plan).len(), 2);
        assert!(first_label_index < second_label_index);
        assert_eq!(plan.pages[0].page_id, "page-1");
        assert_eq!(plan.pages[1].page_id, "page-2");
    }

    /// Confirms the editor exposes primary and continuation pages in the same order as the plan.
    #[test]
    fn page_set_editor_shows_primary_page_before_continuation_pages() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        )];

        let mut table = crate::state::QueryTableObjectV1::new();
        table.columns.push(query_column("a", 120.0));
        table.columns.push(query_column("b", 120.0));
        table.columns.push(query_column("c", 120.0));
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
                query_name: "Query 1".to_string(),
                table,
            }),
        ));
        let assets = ReportAssetsV1::default();
        let query_result = query_result();
        let query_names = vec![String::from("Query 1")];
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
        assert_eq!(plan.pages[0].role, PageRenderPageRoleV1::Primary);
        assert_eq!(plan.pages[1].role, PageRenderPageRoleV1::Continuation);
        assert_eq!(plan.pages[2].role, PageRenderPageRoleV1::Continuation);
        assert_eq!(plan.pages[3].role, PageRenderPageRoleV1::Continuation);
        assert_eq!(plan.pages[0].widgets[0].page_index, 0);
        assert_eq!(plan.pages[1].widgets[0].page_index, 1);
        assert_eq!(plan.pages[2].widgets[0].page_index, 2);
        assert_eq!(plan.pages[3].widgets[0].page_index, 3);
        assert_eq!(plan.pages[0].widgets[0].page_count, 4);
    }

    /// Confirms query-table row pagination creates additional pages when the table is tall.
    #[test]
    fn paginate_query_table_rows_creates_additional_pages_when_row_count_exceeds_available_height() {
        let rows = (0..8)
            .map(|index| ResultRow {
                values: vec![ResultCell::value(format!("row-{index}"))],
            })
            .collect::<Vec<_>>();

        let pages = paginate_query_table_rows(&rows, 80.0);

        assert!(pages.len() > 1);
        assert_eq!(pages.iter().map(|page| page.len()).sum::<usize>(), rows.len());
        assert_eq!(query_table_row_page_count(&rows, 80.0), pages.len());
    }

    /// Confirms query-table total page counts combine horizontal and vertical pagination.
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

        assert_eq!(query_table_total_page_count(&columns, &rows, 140.0, 90.0), 4);
    }

    /// Confirms saved stable columns keep their order while new results are appended to the right.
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
            reconciled.iter().map(|column| column.id.as_str()).collect::<Vec<_>>(),
            vec!["source:stable-a", "source:stable-b", "source:new-c"]
        );
        assert_eq!(reconciled[2].last_seen_index, Some(2));
    }

    /// Confirms the preview and PDF helpers use the same query-table slices and page order.
    #[test]
    fn preview_and_pdf_use_the_same_query_table_page_slices() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        )];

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
                query_name: "Query 1".to_string(),
                table,
            }),
        ));

        let assets = ReportAssetsV1::default();
        let query_result = query_result();
        let query_names = vec![String::from("Query 1")];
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
        assert_eq!(query_table_total_page_count(&columns, &query_result.rows, 240.0, 100.0), 4);

        let pdf_bytes = render_page_render_plan_to_pdf_bytes(&plan).unwrap();
        let pdf_text = String::from_utf8_lossy(&pdf_bytes);
        let first = pdf_text.find(&plan.pages[0].label).unwrap();
        let second = pdf_text.find(&plan.pages[1].label).unwrap();
        let third = pdf_text.find(&plan.pages[2].label).unwrap();
        let fourth = pdf_text.find(&plan.pages[3].label).unwrap();

        assert!(first < second && second < third && third < fourth);
    }

    /// Confirms query-table pagination keeps visible columns in source order and skips hidden ones.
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
        assert_eq!(pages[0].iter().map(|column| column.id.as_str()).collect::<Vec<_>>(), vec!["a", "b", "c"]);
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
        assert_eq!(pages[0].iter().map(|column| column.id.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(pages[1].iter().map(|column| column.id.as_str()).collect::<Vec<_>>(), vec!["c"]);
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
            original.iter().map(|page| page.iter().map(|column| column.id.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>(),
            vec![vec!["a", "b"], vec!["c", "d"]]
        );

        columns[0].width = 90.0;
        let shifted = paginate_query_table_columns(&columns, 300.0);

        assert_eq!(
            shifted.iter().map(|page| page.iter().map(|column| column.id.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>(),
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
        assert_eq!(column.header_style, crate::app_settings::TableTextStylePreference::default());
        assert_eq!(column.body_style, crate::app_settings::TableTextStylePreference::default());
    }

    /// Confirms hidden query-table columns are not included in rendered page slices.
    #[test]
    fn query_table_hidden_columns_do_not_appear_in_the_render_plan() {
        let mut hidden = query_column("hidden", 60.0);
        hidden.visible = false;
        let columns = vec![query_column("visible-a", 60.0), hidden, query_column("visible-b", 60.0)];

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
                .map(|page| page.iter().map(|column| column.id.as_str()).collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            vec![vec!["a", "b"], vec!["c"]]
        );

        columns[0].width = 160.0;
        let shifted = paginate_query_table_columns(&columns, 210.0);
        assert_eq!(
            shifted
                .iter()
                .map(|page| page.iter().map(|column| column.id.as_str()).collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            vec![vec!["a"], vec!["b", "c"]]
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

    /// Builds a compact query result fixture for pagination and body rendering tests.
    fn query_result() -> QueryResult {
        QueryResult {
            columns: vec![
                ResultColumn {
                    name: "left".to_string(),
                },
                ResultColumn {
                    name: "right".to_string(),
                },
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
}
