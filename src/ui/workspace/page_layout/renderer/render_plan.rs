use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::state::{
    PageLayoutV1, PageObjectKindV1, PageObjectV1, PageSetupV1, QueryResult, RectV1, ReportAssetsV1,
    ReportAttachmentsV1, length_to_points,
};
use crate::ui::workspace::page_layout::common::query_table::{
    ColumnFit, query_table_row_slice_count, query_table_total_page_count, query_table_total_page_count_fit,
};
use crate::ui::workspace::page_layout::renderer::render_target::PageRenderTargetV1;
use crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1;

/// What a PDF made from a plan says about its document, besides the report's title.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PdfDocumentInfo {
    /// Who the report is by, when the report says.
    pub(crate) author: Option<String>,
    /// What the report is about, from its description, when it has one.
    pub(crate) subject: Option<String>,
}

/// Shared print-oriented page composition used by preview and PDF export.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PageRenderPlanV1 {
    /// Title of the report being rendered.
    pub(crate) report_title: String,
    /// The author and description that go into the metadata of a PDF.
    pub(crate) document_info: PdfDocumentInfo,
    /// Embedded image assets available to image widgets during rendering.
    pub(crate) assets: ReportAssetsV1,
    /// Embedded attachments available to image widgets during rendering.
    pub(crate) attachments: ReportAttachmentsV1,
    /// Report file path used to resolve relative linked images.
    pub(crate) report_file_path: Option<PathBuf>,
    /// Live query results keyed by query name for query-table body rendering.
    pub(crate) query_results_by_query_id: HashMap<String, QueryResult>,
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
    /// One-based grid row across the whole plan; zero when unknown.
    pub(crate) row_number: usize,
    /// Printed page number: the row number, plus a column letter when the row has several pages.
    pub(crate) number_label: String,
    /// Name of the page set this page belongs to; empty when the set is unnamed.
    pub(crate) page_set_name: String,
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
    /// Original object payload needed by the downstream renderer, shared by all pages the widget is on.
    pub(crate) source: Arc<PageObjectKindV1>,
    /// Total number of pages this widget spans horizontally.
    pub(crate) page_count: usize,
    /// Zero-based page index within the widget's horizontal sequence.
    pub(crate) page_index: usize,
}

/// Identifies the kind of widget that should be rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PageRenderWidgetKindV1 {
    /// Text frame object.
    TextFrame,
    /// Current-date object.
    CurrentDate,
    /// Watermark object.
    Watermark,
    /// Line object.
    Line,
    /// Image frame object.
    ImageFrame,
    /// Query table object.
    QueryTable,
    /// Chart object.
    Chart,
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

impl std::fmt::Display for PageRenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for PageRenderError {}

/// Derives the shared page render plan from the persisted page layout.
/// Returns spreadsheet-style column letters: A, B, ... Z, AA, AB, ...
pub(crate) fn column_letters(mut column: usize) -> String {
    let mut letters = Vec::new();
    loop {
        letters.push(char::from(b'A' + (column % 26) as u8));
        if column < 26 {
            break;
        }
        column = column / 26 - 1;
    }
    letters.iter().rev().collect()
}

/// Returns the printed page number: `3` for a single-page row, `3B` when the row has several pages.
fn page_number_label(row_number: usize, column: usize, columns_per_row: usize) -> String {
    if columns_per_row <= 1 {
        row_number.to_string()
    } else {
        format!("{row_number}{}", column_letters(column))
    }
}

/// The numbered rows (page numbers) that belong to one page set of a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PageSetPages {
    /// Name shown for the page set.
    pub(crate) name: String,
    /// One-based number of the set's first row.
    pub(crate) first_row: usize,
    /// Index in the plan of the set's first sheet, used to draw its preview.
    pub(crate) first_sheet: usize,
    /// How many sheets each of the set's rows prints (more than one when a table spills sideways).
    pub(crate) row_sheets: Vec<usize>,
}

impl PageSetPages {
    /// Returns how many page numbers the set has.
    pub(crate) fn rows(&self) -> usize {
        self.row_sheets.len()
    }

    /// Returns the one-based number of the set's last row.
    pub(crate) fn last_row(&self) -> usize {
        self.first_row + self.rows().saturating_sub(1)
    }
}

impl PageRenderPlanV1 {
    /// Splits the plan's page numbers by page set, in plan order.
    pub(crate) fn page_sets(&self) -> Vec<PageSetPages> {
        let mut sets: Vec<PageSetPages> = Vec::new();
        let mut last_page_id: Option<&str> = None;
        let mut last_row = 0usize;
        for (sheet, page) in self.pages.iter().enumerate().filter(|(_, page)| page.row_number > 0) {
            if last_page_id != Some(page.page_id.as_str()) {
                let name = if page.page_set_name.is_empty() {
                    format!("Page set {}", sets.len() + 1)
                } else {
                    page.page_set_name.clone()
                };
                sets.push(PageSetPages { name, first_row: page.row_number, first_sheet: sheet, row_sheets: Vec::new() });
                last_page_id = Some(page.page_id.as_str());
                last_row = page.row_number - 1;
            }
            let set = sets.last_mut().expect("a set was just pushed");
            if page.row_number == last_row {
                *set.row_sheets.last_mut().expect("the row was counted") += 1;
            } else {
                set.row_sheets.push(1);
                last_row = page.row_number;
            }
        }
        sets
    }

    /// Returns how many numbered rows the plan has.
    pub(crate) fn row_count(&self) -> usize {
        self.pages.iter().map(|page| page.row_number).max().unwrap_or(0)
    }

    /// Returns the plan page indexes belonging to the given zero-based rows, in plan order.
    pub(crate) fn page_indexes_for_rows(&self, rows: &[usize]) -> Vec<usize> {
        self.pages
            .iter()
            .enumerate()
            .filter(|(_, page)| rows.contains(&page.row_number.saturating_sub(1)))
            .map(|(index, _)| index)
            .collect()
    }
}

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
    let query_results_by_query_id = query_names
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

    // Pages are numbered by grid row; a row's pages share the number and add a column letter.
    let mut row_offset = 0usize;
    let pages = page_layout
        .page_definitions
        .iter()
        .enumerate()
        .map(|(page_index, page)| {
            let widgets = page_layout
                .objects
                .iter()
                .filter(|object| is_drawn_on(object, &page.id))
                .map(|object| render_widget_from_object(object, &query_results_by_query_id))
                .collect::<Vec<_>>();
            let page_count = widgets
                .iter()
                .map(|widget| widget.page_count.max(1))
                .max()
                .unwrap_or(1);

            let columns_per_row = widgets
                .iter()
                .find_map(|widget| match &*widget.source {
                    PageObjectKindV1::QueryTable(table) => Some(
                        crate::ui::workspace::page_layout::common::query_table::paginate_query_table_columns_fit(
                            &table.table.columns,
                            crate::state::length_to_points(widget.bounds.width),
                            crate::ui::workspace::page_layout::common::query_table::ColumnFit::from_table(&table.table),
                        )
                        .len()
                        .max(1),
                    ),
                    _ => None,
                })
                .unwrap_or(1)
                .min(page_count.max(1));
            let base_row = row_offset;
            row_offset += page_count.div_ceil(columns_per_row);

            let base_label = if page.name.trim().is_empty() {
                fallback_page_label(report_title, page_index)
            } else {
                page.name.clone()
            };

            let mut derived_pages = Vec::new();
            for continuation_index in 0..page_count {
                let mut page_widgets = widgets
                    .iter()
                    // Tables continue across pages; every other widget repeats on each page.
                    .filter(|widget| {
                        continuation_index < widget.page_count
                            || widget.kind != PageRenderWidgetKindV1::QueryTable
                    })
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
                    row_number: base_row + continuation_index / columns_per_row + 1,
                    number_label: page_number_label(
                        base_row + continuation_index / columns_per_row + 1,
                        continuation_index % columns_per_row,
                        columns_per_row,
                    ),
                    page_set_name: page.name.trim().to_string(),
                    page_id: page.id.clone(),
                    page_index: page_index + continuation_index,
                    role: if continuation_index == 0 {
                        PageRenderPageRoleV1::Primary
                    } else {
                        PageRenderPageRoleV1::Continuation
                    },
                    label,
                    page_setup: page
                        .setup
                        .clone()
                        .unwrap_or_else(|| page_layout.page_setup.clone()),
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
        document_info: PdfDocumentInfo::default(),
        assets: assets.clone(),
        attachments: attachments.clone(),
        report_file_path: report_file_path.map(PathBuf::from),
        query_results_by_query_id,
        pages,
    })
}

/// Returns the derived render-plan page slice.
pub(crate) fn render_plan_pages(plan: &PageRenderPlanV1) -> &[PageRenderPageV1] {
    &plan.pages
}

/// Returns the derived render-plan page that matches the given render target.
///
/// This helper validates the target first using `validate_page_render_target`
/// from ticket 024, then returns the matching derived page. It is useful when
/// you need both validation and the page object in a single call.
///
/// # Arguments
///
/// * `plan` - The render plan containing the derived pages.
/// * `target` - The page target identifying which page slice to return.
///
/// # Returns
///
/// Returns `Ok(&PageRenderPageV1)` with the matching derived page, or
/// `Err(PageRenderError)` if the target is invalid.
#[cfg(test)]
pub fn page_render_page_for_target<'a>(
    plan: &'a PageRenderPlanV1,
    target: &super::render_target::PageRenderTargetV1,
) -> Result<&'a PageRenderPageV1, PageRenderError> {
    use crate::ui::workspace::page_layout::renderer::render_target::validate_page_render_target;

    // Reuse the validation logic from ticket 024
    validate_page_render_target(plan, target)?;

    // Now that we know the target is valid, find the matching page
    // (This reuses the lookup logic from render_target.rs)
    Ok(super::render_target::page_render_page_for_target(
        plan, target,
    )?)
}

/// Returns the display label for a valid page render target.
///
/// This helper validates the target first using `validate_page_render_target`
/// from ticket 024, then returns the display label using the canonical label
/// formatting helper from `render_target.rs`.
///
/// The label format depends on whether the page has continuation slices:
/// - Primary pages with no continuations: "1", "2", "3", etc.
/// - Primary pages with continuations: "1A", "2A", etc.
/// - Continuation pages: "1B", "1C", etc.
///
/// # Arguments
///
/// * `plan` - The render plan containing the derived pages.
/// * `target` - The page target identifying which page to label.
///
/// # Returns
///
/// Returns `Ok(String)` with the display label, or `Err(PageRenderError)` if
/// the target is invalid.
#[cfg(test)]
pub fn page_render_target_label(
    plan: &PageRenderPlanV1,
    target: &super::render_target::PageRenderTargetV1,
) -> Result<String, PageRenderError> {
    use crate::ui::workspace::page_layout::renderer::render_target::{
        page_render_continuation_count, page_render_target_display_label,
        validate_page_render_target,
    };

    // Reuse the validation logic from ticket 024
    validate_page_render_target(plan, target)?;

    // Determine if this page has continuation slices
    let continuation_count = page_render_continuation_count(plan, &target.page_id);
    let has_continuations = continuation_count > 1;

    // Use the canonical label formatting helper from render_target.rs
    Ok(page_render_target_display_label(target, has_continuations))
}

/// Returns a render context for the requested page target.
///
/// # Arguments
///
/// * `plan` - The render plan containing the derived pages.
/// * `target` - The page target identifying which page slice to render.
///
/// # Returns
///
/// Returns `PageRenderError` if the page target does not exist in the plan.
#[cfg(test)]
pub fn render_plan_context_for_target(
    plan: &PageRenderPlanV1,
    target: &super::render_target::PageRenderTargetV1,
) -> Result<super::render_context::PageRenderContextV1, PageRenderError> {
    use crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1;
    use crate::ui::workspace::page_layout::renderer::render_target::page_render_page_for_target;

    let page = page_render_page_for_target(plan, target)?;
    let context = PageRenderContextV1::from_plan_page_target(plan, page, target.clone());
    Ok(context)
}

/// Returns all render contexts in render order.
///
/// # Arguments
///
/// * `plan` - The render plan containing the derived pages.
///
/// # Returns
///
/// Returns `Ok(Vec<PageRenderContextV1>)` with all derived render contexts
/// in the same order as the pages in the plan, or `Err(PageRenderError)` if
/// any context resolution fails.
#[cfg(test)]
pub fn render_plan_contexts_in_render_order(
    plan: &PageRenderPlanV1,
) -> Result<Vec<super::render_context::PageRenderContextV1>, PageRenderError> {
    use crate::ui::workspace::page_layout::renderer::render_target::page_render_targets_for_plan;

    let targets = page_render_targets_for_plan(plan);
    let mut contexts = Vec::with_capacity(targets.len());

    for target in targets {
        let context = render_plan_context_for_target(plan, &target)?;
        contexts.push(context);
    }

    Ok(contexts)
}

/// Returns the widget slice context for a widget on a derived page.
///
/// This helper resolves the column and row slice indexes for a widget
/// based on its page index within the widget's horizontal sequence.
///
/// # Arguments
///
/// * `plan` - The render plan containing the derived pages.
/// * `page` - The derived page containing the widget.
/// * `widget` - The widget to resolve slice context for.
///
/// # Returns
///
/// Returns `Ok(PageRenderWidgetSliceContextV1)` with the resolved slice context,
/// or `Err(PageRenderError)` if the widget page index is out of range.
pub fn page_render_widget_slice_context_for_widget(
    plan: &PageRenderPlanV1,
    page: &PageRenderPageV1,
    widget: &PageRenderWidgetV1,
) -> Result<PageRenderWidgetSliceContextV1, PageRenderError> {
    // For simple widgets, always return a single-slice context
    if !matches!(widget.kind, PageRenderWidgetKindV1::QueryTable) {
        let target = PageRenderTargetV1::new(page.page_id.clone(), page.page_index, 0);
        return Ok(PageRenderWidgetSliceContextV1::new(
            target,
            widget.object_id.clone(),
            0, // column_slice_index
            1, // column_slice_count
            0, // row_slice_index
            1, // row_slice_count
        ));
    }

    // For query-table widgets, resolve column and row slice indexes
    // Find the query result for this widget
    let query_name = match &*widget.source {
        PageObjectKindV1::QueryTable(qt) => qt.query_key(),
        _ => return Err(PageRenderError::new("Widget is not a query table")),
    };

    // A table with no query, or whose query is gone, has no data and shows only its frame.
    let Some(query_result) = plan.query_results_by_query_id.get(&query_name) else {
        let target = PageRenderTargetV1::new(page.page_id.clone(), page.page_index, 0);
        return Ok(PageRenderWidgetSliceContextV1::new(target, widget.object_id.clone(), 0, 1, 0, 1));
    };

    // Get the table columns from the widget's source
    let table_columns = match &*widget.source {
        PageObjectKindV1::QueryTable(qt) => &qt.table.columns,
        _ => return Err(PageRenderError::new("Widget is not a query table")),
    };

    // Get the table dimensions from the widget
    let table_width = widget.bounds.width.value;
    let table_height = widget.bounds.height.value
        ;
    let table_height = match &*widget.source {
        PageObjectKindV1::QueryTable(qt) => {
            crate::ui::workspace::page_layout::common::query_table::ColumnFit::from_table(&qt.table)
                .rows_height(table_height)
        }
        _ => table_height,
    };

    // Calculate total page count using the query table helper
    let total_pages =
        query_table_total_page_count(table_columns, &query_result.rows, table_width, table_height);

    // Validate widget page index
    if widget.page_index >= total_pages {
        return Err(PageRenderError::new(format!(
            "Widget page index {} is out of range for total pages {}",
            widget.page_index, total_pages
        )));
    }

    // Calculate column and row slice indexes from the widget page index
    // First, get the column slice count
    let column_slices =
        crate::ui::workspace::page_layout::common::query_table::paginate_query_table_columns(
            table_columns,
            table_width,
        );
    let column_slice_count = column_slices.len();

    if column_slice_count == 0 {
        return Err(PageRenderError::new(
            "No column slices found for query table",
        ));
    }

    let column_slice_index = widget.page_index % column_slice_count;
    let row_slice_index = widget.page_index / column_slice_count;

    let row_slice_count = query_table_row_slice_count(query_result.rows.len(), table_height);

    let target = PageRenderTargetV1::new(page.page_id.clone(), page.page_index, 0);
    Ok(PageRenderWidgetSliceContextV1::new(
        target,
        widget.object_id.clone(),
        column_slice_index,
        column_slice_count,
        row_slice_index,
        row_slice_count,
    ))
}

/// Returns a display label for a page when the saved page name is blank.
fn fallback_page_label(report_title: &str, page_index: usize) -> String {
    if report_title.trim().is_empty() {
        format!("Page {}", page_index + 1)
    } else {
        format!("{report_title} - Page {}", page_index + 1)
    }
}

/// How many pages an object of a page definition continues over. Only tables continue.
fn object_page_count<'a>(object: &PageObjectV1, result_of: impl Fn(&str) -> Option<&'a QueryResult>) -> usize {
    match &object.kind {
        PageObjectKindV1::QueryTable(table) => query_table_total_page_count_fit(
            &table.table.columns,
            result_of(&table.query_key()).map(|result| result.rows.as_slice()).unwrap_or_default(),
            length_to_points(object.top_left_rect().width),
            length_to_points(object.top_left_rect().height),
            ColumnFit::from_table(&table.table),
        ),
        _ => 1,
    }
}

/// Whether an object is drawn on the pages of a page definition. A widget this build does not know is not drawn.
fn is_drawn_on(object: &PageObjectV1, page_id: &str) -> bool {
    object.page_id == page_id && object.visible && !object.kind.is_unknown()
}

/// How many pages a page definition makes, which is what [`derive_page_render_plan`] would make of it, without making
/// them.
pub(crate) fn page_count_of<'a>(
    page_id: &str,
    objects: &[PageObjectV1],
    result_of: impl Fn(&str) -> Option<&'a QueryResult>,
) -> usize {
    objects
        .iter()
        .filter(|object| is_drawn_on(object, page_id))
        .map(|object| object_page_count(object, &result_of).max(1))
        .max()
        .unwrap_or(1)
}

/// Builds one derived widget record from one saved page object.
fn render_widget_from_object(
    object: &PageObjectV1,
    query_results_by_query_id: &HashMap<String, QueryResult>,
) -> PageRenderWidgetV1 {
    let page_count = object_page_count(object, |key| query_results_by_query_id.get(key));
    PageRenderWidgetV1 {
        object_id: object.id.clone(),
        z_index: object.z_index,
        kind: widget_kind_from_object(object),
        bounds: object.top_left_rect(),
        editable: !object.locked,
        source: Arc::new(object.kind.clone()),
        page_count,
        page_index: 0,
    }
}

/// Converts the stored object kind into a render-plan widget kind.
fn widget_kind_from_object(object: &PageObjectV1) -> PageRenderWidgetKindV1 {
    match &object.kind {
        PageObjectKindV1::TextFrame(_) => PageRenderWidgetKindV1::TextFrame,
        PageObjectKindV1::CurrentDate(_) => PageRenderWidgetKindV1::CurrentDate,
        PageObjectKindV1::Watermark(_) => PageRenderWidgetKindV1::Watermark,
        PageObjectKindV1::Line(_) => PageRenderWidgetKindV1::Line,
        PageObjectKindV1::ImageFrame(_) => PageRenderWidgetKindV1::ImageFrame,
        PageObjectKindV1::QueryTable(_) => PageRenderWidgetKindV1::QueryTable,
        PageObjectKindV1::Chart(_) => PageRenderWidgetKindV1::Chart,
        // Unknown widgets are filtered out before a render widget is built.
        PageObjectKindV1::Unknown(_) => unreachable!("unknown widgets are not part of a render plan"),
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
        PageRenderPageRoleV1, PageRenderWidgetKindV1, derive_page_render_plan,
        page_render_page_for_target, page_render_target_label,
        page_render_widget_slice_context_for_widget, render_plan_context_for_target,
        render_plan_contexts_in_render_order, render_plan_pages,
    };
    use crate::state::{
        LengthV1, PageDefinitionV1, PageLayoutV1, PageObjectKindV1, PageObjectV1, RectV1,
        ReportAssetsV1, ReportAttachmentsV1, TextFrameObjectV1, TextRunV1,
    };
    use crate::ui::workspace::page_layout::renderer::render_target::PageRenderTargetV1;
    use relm4::gtk::pango::Context;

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
        let pango_context = Context::new();
        let pdf_bytes =
            crate::export::pdf::render_page_render_plan_to_pdf_bytes(&plan, &pango_context)
                .unwrap();

        assert_eq!(render_plan_pages(&plan).len(), 2);
        assert_eq!(
            crate::ui::workspace::page_layout::renderer::cairo_draw::pdf_page_count(&pdf_bytes),
            2
        );
        assert_eq!(plan.pages[0].page_id, "page-1");
        assert_eq!(plan.pages[1].page_id, "page-2");
    }

    #[test]
    fn render_plan_context_for_target_builds_context_for_primary_pages() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: super::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            }],
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = render_plan_context_for_target(&plan, &target).unwrap();

        assert_eq!(context.display_label(), "Page 1");
        assert_eq!(context.page_role(), PageRenderPageRoleV1::Primary);
        assert_eq!(context.report_title(), "Test");
    }

    #[test]
    fn render_plan_context_for_target_builds_context_for_continuation_pages() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: super::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: super::PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        let target = PageRenderTargetV1::new("page-1", 1, 1);
        let context = render_plan_context_for_target(&plan, &target).unwrap();

        assert_eq!(context.display_label(), "Page 1 - Continuation 1");
        assert_eq!(context.page_role(), PageRenderPageRoleV1::Continuation);
    }

    #[test]
    fn render_plan_contexts_in_render_order_match_the_derived_page_order() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: super::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-2".to_string(),
                    page_index: 1,
                    role: super::PageRenderPageRoleV1::Primary,
                    label: "Page 2".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        let contexts = render_plan_contexts_in_render_order(&plan)
            .expect("render_plan_contexts_in_render_order should succeed");

        assert_eq!(contexts.len(), 2);
        assert_eq!(contexts[0].display_label(), "Page 1");
        assert_eq!(contexts[1].display_label(), "Page 2");
    }

    #[test]
    fn render_plan_context_for_target_rejects_invalid_page_targets() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: super::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            }],
        };

        // Invalid page ID
        let target = PageRenderTargetV1::new("page-999", 0, 0);
        let result = render_plan_context_for_target(&plan, &target);
        assert!(result.is_err());

        // Invalid continuation index
        let target = PageRenderTargetV1::new("page-1", 0, 5);
        let result = render_plan_context_for_target(&plan, &target);
        assert!(result.is_err());
    }

    #[test]
    fn page_render_widget_slice_context_for_widget_uses_single_slices_for_simple_widgets() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: super::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![super::PageRenderWidgetV1 {
                    object_id: "widget-1".to_string(),
                    z_index: 0,
                    kind: super::PageRenderWidgetKindV1::TextFrame,
                    bounds: RectV1::new(
                        LengthV1::points(0.0),
                        LengthV1::points(0.0),
                        LengthV1::points(100.0),
                        LengthV1::points(50.0),
                    ),
                    editable: true,
                    source: PageObjectKindV1::TextFrame(TextFrameObjectV1::default()).into(),
                    page_count: 1,
                    page_index: 0,
                }],
            }],
        };

        let page = &plan.pages[0];
        let widget = &plan.pages[0].widgets[0];

        let context = page_render_widget_slice_context_for_widget(&plan, page, widget).unwrap();

        assert_eq!(context.column_slice_index(), 0);
        assert_eq!(context.column_slice_count(), 1);
        assert_eq!(context.row_slice_index(), 0);
        assert_eq!(context.row_slice_count(), 1);
        assert!(context.is_primary_slice());
    }

    #[test]
    fn page_render_widget_slice_context_for_widget_resolves_query_table_column_and_row_slices() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        )];

        let columns = vec![
            crate::state::QueryTableColumnV1::field(
                "col-a".to_string(),
                "field-a".to_string(),
                "Column A".to_string(),
            ),
            crate::state::QueryTableColumnV1::field(
                "col-b".to_string(),
                "field-b".to_string(),
                "Column B".to_string(),
            ),
        ];

        let mut table = crate::state::QueryTableObjectV1::new();
        table.columns = columns.clone();
        layout.objects.push(PageObjectV1::new(
            "table".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(200.0),
                LengthV1::points(100.0),
            ),
            PageObjectKindV1::QueryTable(crate::state::QueryTableFrameObjectV1 {
                query_id: "2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string(),
                table,
            }),
        ));

        let assets = ReportAssetsV1::default();
        let query_result = crate::state::QueryResult {
            columns: vec![
                crate::state::ResultColumn::new("field-a".to_string(), None),
                crate::state::ResultColumn::new("field-b".to_string(), None),
            ],
            rows: (0..4)
                .map(|index| crate::state::ResultRow {
                    values: vec![
                        crate::state::ResultCell::value(format!("row-{index}-a")),
                        crate::state::ResultCell::value(format!("row-{index}-b")),
                    ],
                })
                .collect(),
            row_count: 4,
        };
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

        let page = &plan.pages[0];
        let widget = &plan.pages[0].widgets[0];

        let context = page_render_widget_slice_context_for_widget(&plan, page, widget).unwrap();

        // 1 column slice per page (100+100=200 exactly fits, but pagination logic may split)
        // 2 row slices (4 rows / 2 per page with 100pt height)
        assert_eq!(context.column_slice_count(), 1);
        assert_eq!(context.row_slice_count(), 2);
        assert_eq!(context.column_slice_index(), 0);
        assert_eq!(context.row_slice_index(), 0);
    }

    #[test]
    fn page_render_widget_slice_context_for_widget_rejects_out_of_range_widget_page_indexes() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::from([(
                "2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string(),
                crate::state::QueryResult { columns: Vec::new(), rows: Vec::new().into(), row_count: 0 },
            )]),
            pages: vec![super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: super::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![super::PageRenderWidgetV1 {
                    object_id: "widget-1".to_string(),
                    z_index: 0,
                    kind: super::PageRenderWidgetKindV1::QueryTable,
                    bounds: RectV1::new(
                        LengthV1::points(0.0),
                        LengthV1::points(0.0),
                        LengthV1::points(100.0),
                        LengthV1::points(50.0),
                    ),
                    editable: true,
                    source: PageObjectKindV1::QueryTable(crate::state::QueryTableFrameObjectV1 {
                        query_id: "2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string(),
                        table: crate::state::QueryTableObjectV1::new(),
                    }).into(),
                    page_count: 2,
                    page_index: 5, // Out of range
                }],
            }],
        };

        let page = &plan.pages[0];
        let widget = &plan.pages[0].widgets[0];

        let result = page_render_widget_slice_context_for_widget(&plan, page, widget);
        assert!(result.is_err());
    }

    #[test]
    fn page_render_page_for_target_returns_the_matching_derived_page() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: super::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: super::PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        // Valid primary target
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let page = page_render_page_for_target(&plan, &target).unwrap();
        assert_eq!(page.page_id, "page-1");
        assert_eq!(page.page_index, 0);
        assert_eq!(page.role, super::PageRenderPageRoleV1::Primary);

        // Valid continuation target
        let target = PageRenderTargetV1::new("page-1", 1, 1);
        let page = page_render_page_for_target(&plan, &target).unwrap();
        assert_eq!(page.page_id, "page-1");
        assert_eq!(page.page_index, 1);
        assert_eq!(page.role, super::PageRenderPageRoleV1::Continuation);
    }

    #[test]
    fn page_render_page_for_target_rejects_invalid_targets() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: super::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            }],
        };

        // Invalid page ID
        let target = PageRenderTargetV1::new("page-999", 0, 0);
        let result = page_render_page_for_target(&plan, &target);
        assert!(result.is_err());

        // Invalid continuation index
        let target = PageRenderTargetV1::new("page-1", 0, 5);
        let result = page_render_page_for_target(&plan, &target);
        assert!(result.is_err());
    }

    #[test]
    fn page_render_target_label_matches_the_display_label_for_primary_and_continuation_pages() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![
                super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: super::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: super::PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        // Primary target with continuations should get "1A"
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let label = page_render_target_label(&plan, &target).unwrap();
        assert_eq!(label, "1A");

        // Continuation target should get "1B"
        let target = PageRenderTargetV1::new("page-1", 1, 1);
        let label = page_render_target_label(&plan, &target).unwrap();
        assert_eq!(label, "1B");
    }

    #[test]
    fn page_render_target_label_rejects_invalid_targets() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: vec![super::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: super::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            }],
        };

        // Invalid page ID
        let target = PageRenderTargetV1::new("page-999", 0, 0);
        let result = page_render_target_label(&plan, &target);
        assert!(result.is_err());

        // Invalid continuation index
        let target = PageRenderTargetV1::new("page-1", 0, 5);
        let result = page_render_target_label(&plan, &target);
        assert!(result.is_err());
    }

    /// A widget this build does not know is not part of what is drawn, printed or exported, and
    /// does not stop the widgets around it from being drawn.
    #[test]
    fn unknown_widgets_are_left_out_of_the_render_plan() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string())];
        let bounds = || RectV1::new(LengthV1::points(0.0), LengthV1::points(0.0), LengthV1::points(50.0), LengthV1::points(20.0));
        layout.objects = vec![
            PageObjectV1::new(
                "known".to_string(),
                "page-1".to_string(),
                bounds(),
                PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("Hello".to_string())),
            ),
            PageObjectV1::new(
                "chart".to_string(),
                "page-1".to_string(),
                bounds(),
                PageObjectKindV1::Unknown(crate::state::UnknownWidgetV1 {
                    type_name: "bar_chart".to_string(),
                    config: Some(serde_json::json!({ "version": 2 })),
                }),
            ),
        ];
        let plan = derive_page_render_plan(
            "Report",
            &[],
            &layout,
            &ReportAssetsV1::default(),
            &crate::state::ReportAttachmentsV1::default(),
            None,
            &[],
        )
        .unwrap();
        let widgets = &render_plan_pages(&plan)[0].widgets;
        assert_eq!(widgets.len(), 1);
        assert_eq!(widgets[0].object_id, "known");
    }
}

#[cfg(test)]
mod row_numbering_tests {
    #[test]
    fn page_sets_group_rows_by_page_definition() {
        let mut plan = plan_with_rows(&[(1, ""), (2, "A"), (2, "B"), (3, ""), (4, "")]);
        for (index, page) in plan.pages.iter_mut().enumerate() {
            page.page_id = if index < 3 { "one" } else { "two" }.to_string();
        }
        plan.pages[0].page_set_name = "Orders".to_string();
        let sets = plan.page_sets();
        assert_eq!(sets.len(), 2);
        assert_eq!((sets[0].name.as_str(), sets[0].first_row, sets[0].row_sheets.clone()), ("Orders", 1, vec![1, 2]));
        assert_eq!((sets[1].name.as_str(), sets[1].first_row, sets[1].last_row()), ("Page set 2", 3, 4));
    }

    use super::{PageRenderPageRoleV1, PageRenderPageV1, PageRenderPlanV1, column_letters, page_number_label};
    use std::collections::HashMap;

    fn plan_with_rows(rows: &[(usize, &str)]) -> PageRenderPlanV1 {
        PageRenderPlanV1 {
            report_title: "t".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: HashMap::new(),
            pages: rows
                .iter()
                .enumerate()
                .map(|(index, (row, label))| PageRenderPageV1 {
                    page_id: "p".to_string(),
                    page_index: index,
                    role: PageRenderPageRoleV1::Primary,
                    label: "p".to_string(),
                    row_number: *row,
                    page_set_name: String::new(),
                    number_label: label.to_string(),
                    page_setup: Default::default(),
                    widgets: Vec::new(),
                })
                .collect(),
        }
    }

    /// A table wide enough to run past Z and AZ keeps spreadsheet-style labels on every row.
    #[test]
    fn very_wide_tables_label_pages_like_spreadsheet_columns() {
        use super::derive_page_render_plan;
        use crate::state::{
            LengthV1, PageDefinitionV1, PageLayoutV1, PageObjectKindV1, PageObjectV1, RectV1,
        };
        let mut layout = PageLayoutV1::default();
        layout.page_definitions =
            vec![PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string())];
        let mut table = crate::state::QueryTableObjectV1::new();
        for index in 0..60 {
            let mut column = crate::state::QueryTableColumnV1::field(
                format!("c{index}"),
                format!("f{index}"),
                format!("F{index}"),
            );
            // Wider than the table, so every column sits on its own page.
            column.width = 300.0;
            table.columns.push(column);
        }
        layout.objects.push(PageObjectV1::new(
            "table".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(200.0),
                LengthV1::points(100.0),
            ),
            PageObjectKindV1::QueryTable(crate::state::QueryTableFrameObjectV1 {
                query_id: "2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string(),
                table,
            }),
        ));
        let result = crate::state::QueryResult {
            columns: (0..60)
                .map(|index| crate::state::ResultColumn::new(format!("f{index}"), None))
                .collect(),
            rows: (0..30)
                .map(|row| crate::state::ResultRow {
                    values: (0..60)
                        .map(|col| crate::state::ResultCell::value(format!("{row}-{col}")))
                        .collect(),
                })
                .collect(),
            row_count: 30,
        };
        let plan = derive_page_render_plan(
            "Wide",
            &["2d0040ad-214e-54bf-88ef-80c9f0c84ebd".to_string()],
            &layout,
            &Default::default(),
            &Default::default(),
            None,
            &[Some(&result)],
        )
        .unwrap();
        let labels: Vec<&str> = plan.pages.iter().map(|p| p.number_label.as_str()).collect();
        assert!(labels.len() >= 120, "expected at least two rows of 60 pages");
        assert_eq!(&labels[..3], ["1A", "1B", "1C"]);
        assert_eq!(labels[25], "1Z");
        assert_eq!(labels[26], "1AA");
        assert_eq!(labels[51], "1AZ");
        assert_eq!(labels[52], "1BA");
        assert_eq!(labels[59], "1BH");
        assert_eq!(labels[60], "2A");
        assert_eq!(plan.pages[60].row_number, 2);
        assert_eq!(plan.page_indexes_for_rows(&[1]).len(), 60);
    }

    #[test]
    fn selecting_a_row_selects_every_sheet_in_it() {
        let plan = plan_with_rows(&[(1, "1A"), (1, "1B"), (2, "2A"), (2, "2B"), (3, "3A"), (3, "3B")]);
        assert_eq!(plan.row_count(), 3);
        assert_eq!(plan.page_indexes_for_rows(&[0, 2]), vec![0, 1, 4, 5]);
        assert_eq!(plan.page_indexes_for_rows(&[1]), vec![2, 3]);
    }

    #[test]
    fn column_letters_follow_spreadsheet_naming() {
        assert_eq!(column_letters(0), "A");
        assert_eq!(column_letters(25), "Z");
        assert_eq!(column_letters(26), "AA");
        assert_eq!(column_letters(27), "AB");
        assert_eq!(column_letters(52), "BA");
        assert_eq!(column_letters(51), "AZ");
        assert_eq!(column_letters(53), "BB");
        assert_eq!(column_letters(701), "ZZ");
        assert_eq!(column_letters(702), "AAA");
        assert_eq!(column_letters(18277), "ZZZ");
    }

    #[test]
    fn single_page_rows_use_plain_numbers_and_wide_rows_add_letters() {
        assert_eq!(page_number_label(3, 0, 1), "3");
        assert_eq!(page_number_label(3, 0, 3), "3A");
        assert_eq!(page_number_label(3, 2, 3), "3C");
    }
}
