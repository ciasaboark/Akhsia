//! Widget render dispatch and legacy bridge.
//!
//! This module provides a registry-based dispatch system for widget rendering
//! with a fallback to legacy helper functions. This allows incremental migration
//! of widgets to the shared render contract without forcing an all-at-once change.

use std::cell::RefCell;
use std::collections::HashMap;

use relm4::gtk;

use crate::state::{
    CurrentDateObjectV1, ImageFrameObjectV1, LengthV1, LineObjectV1, QueryTableFrameObjectV1,
    TextFrameObjectV1, TextRenderContextV1, WatermarkObjectV1, length_to_points,
};
use crate::ui::workspace::page_layout::common::query_table::{
    paginate_query_table_columns, query_table_row_slice_count, query_table_rows_for_page_slice, query_table_total_page_count,
};
use crate::ui::workspace::page_layout::common::watermark::{
    watermark_repeat_step, watermark_tile_positions,
};

use super::render_context::PageRenderContextV1;
use super::render_plan::{PageRenderWidgetKindV1, PageRenderWidgetV1};
use super::widget_render_contract::{PageRenderDrawSinkV1, PageRenderableWidgetV1};
use super::widget_slice_context::PageRenderWidgetSliceContextV1;

/// Snapshot of legacy date text values that can be reused by background renders.
#[derive(Clone, Debug, Default)]
pub(crate) struct LegacyRenderDateTextsV1 {
    /// Generated-date text used by legacy text-frame rendering.
    pub(crate) generated_date_text: String,
    /// Current-date text keyed by the object's saved format string.
    pub(crate) current_date_texts_by_format: HashMap<Option<String>, String>,
}

thread_local! {
    static LEGACY_RENDER_DATE_TEXTS: RefCell<Option<LegacyRenderDateTextsV1>> = const { RefCell::new(None) };
}

/// Installs a legacy date-text snapshot for the current thread.
pub(crate) fn install_legacy_render_date_texts(texts: LegacyRenderDateTextsV1) {
    LEGACY_RENDER_DATE_TEXTS.with(|slot| {
        *slot.borrow_mut() = Some(texts);
    });
}

/// Clears any legacy date-text snapshot for the current thread.
pub(crate) fn clear_legacy_render_date_texts() {
    LEGACY_RENDER_DATE_TEXTS.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

fn legacy_render_date_texts<R>(f: impl FnOnce(&LegacyRenderDateTextsV1) -> R) -> Option<R> {
    LEGACY_RENDER_DATE_TEXTS.with(|slot| slot.borrow().as_ref().map(f))
}

/// Registry that maps widget kinds to their render implementations.
///
/// This registry holds boxed implementations of `PageRenderableWidgetV1`
/// that can be dispatched to during rendering. It is used by the shared
/// renderer to call widget implementations without knowing the concrete type.
pub struct PageRenderableWidgetRegistryV1 {
    /// Map of widget kinds to their render implementations.
    renderers: HashMap<PageRenderWidgetKindV1, Box<dyn PageRenderableWidgetV1>>,
}

impl PageRenderableWidgetRegistryV1 {
    /// Creates a new empty widget registry.
    pub fn new() -> Self {
        Self {
            renderers: HashMap::new(),
        }
    }

    /// Registers a widget renderer for a given kind.
    ///
    /// # Arguments
    ///
    /// * `kind` - The widget kind to register.
    /// * `renderer` - The boxed renderer implementation.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn insert(
        &mut self,
        kind: PageRenderWidgetKindV1,
        renderer: Box<dyn PageRenderableWidgetV1>,
    ) {
        self.renderers.insert(kind, renderer);
    }

    /// Returns true if a renderer is registered for the given kind.
    pub fn contains_kind(&self, kind: &PageRenderWidgetKindV1) -> bool {
        self.renderers.contains_key(kind)
    }
}

impl Default for PageRenderableWidgetRegistryV1 {
    fn default() -> Self {
        Self::new()
    }
}

/// Renders a widget using the registry-based dispatch.
///
/// This function looks up the widget kind in the registry and calls
/// the registered renderer. If no renderer is registered, it returns
/// an error without calling any legacy helpers.
///
/// # Arguments
///
/// * `registry` - The widget renderer registry.
/// * `widget` - The widget to render.
/// * `context` - The page render context.
/// * `slice_context` - The widget slice context.
/// * `draw_sink` - The draw sink to emit rendering operations.
///
/// # Returns
///
/// Returns `Ok(())` if the widget was rendered, or `Err(PageRenderError)`
/// if no renderer is registered for the widget kind.
pub fn render_page_widget(
    registry: &PageRenderableWidgetRegistryV1,
    widget: &PageRenderWidgetV1,
    context: &PageRenderContextV1,
    slice_context: &PageRenderWidgetSliceContextV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) -> Result<(), PageRenderError> {
    let kind = widget.kind;

    match registry.renderers.get(&kind) {
        Some(renderer) => {
            renderer.render(context, slice_context, draw_sink);
            Ok(())
        }
        None => Err(PageRenderError::new(format!(
            "No renderer registered for widget kind: {:?}",
            kind
        ))),
    }
}

/// Renders a widget using the legacy fallback path.
///
/// This helper contains the legacy rendering implementation for widget kinds
/// that have not yet been migrated to the shared widget registry. When a
/// widget kind has no registry entry, this function is called to render it
/// using the legacy backend-specific logic.
///
/// The legacy fallback bridge converts the widget's PageObjectKindV1 source
/// into draw operations that work with the shared contract's draw sink.
///
/// # Arguments
///
/// * `widget` - The widget to render.
/// * `context` - The page render context.
/// * `slice_context` - The widget slice context.
/// * `draw_sink` - The draw sink to emit rendering operations.
///
/// # Returns
///
/// Returns `Ok(())` if the widget was rendered successfully, or `Err(PageRenderError)`
/// if the legacy implementation cannot render the widget kind.
pub fn render_page_widget_legacy(
    widget: &PageRenderWidgetV1,
    context: &PageRenderContextV1,
    slice_context: &PageRenderWidgetSliceContextV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) -> Result<(), PageRenderError> {
    // Render based on widget kind using the legacy object types
    match &*widget.source {
        crate::state::PageObjectKindV1::Unknown(_) => Ok(()),
        crate::state::PageObjectKindV1::TextFrame(text_frame) => {
            render_legacy_text_frame(text_frame, context, widget, draw_sink);
            Ok(())
        }
        crate::state::PageObjectKindV1::CurrentDate(current_date) => {
            render_legacy_current_date(current_date, widget, draw_sink);
            Ok(())
        }
        crate::state::PageObjectKindV1::Watermark(watermark) => {
            render_legacy_watermark(watermark, widget, draw_sink);
            Ok(())
        }
        crate::state::PageObjectKindV1::Line(line) => {
            render_legacy_line(line, widget, draw_sink);
            Ok(())
        }
        crate::state::PageObjectKindV1::ImageFrame(image_frame) => {
            render_legacy_image_frame(image_frame, widget, draw_sink);
            Ok(())
        }
        crate::state::PageObjectKindV1::QueryTable(query_table) => {
            render_legacy_query_table(query_table, context, widget, slice_context, draw_sink)
        }
        // Charts are images; the page renderer draws them, so this text-oriented path has nothing to emit.
        crate::state::PageObjectKindV1::Chart(_) => Ok(()),
    }
}

/// Renders a widget with fallback to legacy helper.
///
/// This function first tries to render using the registry. If no
/// renderer is registered, it falls back to the legacy helper.
///
/// # Arguments
///
/// * `registry` - The widget renderer registry.
/// * `widget` - The widget to render.
/// * `context` - The page render context.
/// * `slice_context` - The widget slice context.
/// * `draw_sink` - The draw sink to emit rendering operations.
///
/// # Returns
///
/// Returns `Ok(())` if the widget was rendered (via registry or legacy),
/// or `Err(PageRenderError)` if neither path can render the widget kind.
pub fn render_page_widget_with_legacy_fallback(
    registry: &PageRenderableWidgetRegistryV1,
    widget: &PageRenderWidgetV1,
    context: &PageRenderContextV1,
    slice_context: &PageRenderWidgetSliceContextV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) -> Result<(), PageRenderError> {
    let kind = widget.kind;

    if registry.contains_kind(&kind) {
        // Use registry-based rendering
        render_page_widget(registry, widget, context, slice_context, draw_sink)
    } else {
        // Fall back to legacy rendering
        render_page_widget_legacy(widget, context, slice_context, draw_sink)
    }
}

/// Returns the current generated date text used by the legacy bridge.
fn legacy_generated_date_text() -> String {
    if let Some(text) = legacy_render_date_texts(|texts| texts.generated_date_text.clone()) {
        return text;
    }

    crate::formatting::current_date_text(None)
}

/// Formats the current date using the saved format string used by the legacy bridge.
fn legacy_current_date_text(format: &Option<String>) -> String {
    if let Some(text) =
        legacy_render_date_texts(|texts| texts.current_date_texts_by_format.get(format).cloned())
            .flatten()
    {
        return text;
    }

    crate::formatting::current_date_text(format.as_deref())
}

/// Renders a text frame using the stored text runs and style.
fn render_legacy_text_frame(
    text_frame: &TextFrameObjectV1,
    context: &PageRenderContextV1,
    widget: &PageRenderWidgetV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) {
    draw_legacy_widget_bounds(widget, draw_sink);

    let text = text_frame.render_plain_text(&TextRenderContextV1 {
page_label: None,
page_set_name: None,
        report_title: context.report_title.clone(),
        generated_date: legacy_generated_date_text(),
        page_number: context.page_index + 1,
            total_pages: context.page_index + 1,
        sequence_number: context.page_index + 1,
        total_sequence: context.page_index + 1,
    });
    if text.is_empty() {
        return;
    }

    let font_size = text_frame.style.font_size;
    let y_pos = LengthV1::points(widget.bounds.y.value + font_size.value);
    draw_sink.draw_text(&text, widget.bounds.x, y_pos, font_size);
}

/// Renders a current-date object using the stored formatting and style.
fn render_legacy_current_date(
    current_date: &CurrentDateObjectV1,
    widget: &PageRenderWidgetV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) {
    draw_legacy_widget_bounds(widget, draw_sink);

    let text = legacy_current_date_text(&current_date.format);
    if text.is_empty() {
        return;
    }

    let font_size = current_date.style.font_size;
    let y_pos = LengthV1::points(widget.bounds.y.value + font_size.value);
    draw_sink.draw_text(&text, widget.bounds.x, y_pos, font_size);
}

/// Renders one watermark using the stored preset text and repetition rules.
fn render_legacy_watermark(
    watermark: &WatermarkObjectV1,
    widget: &PageRenderWidgetV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) {
    draw_legacy_widget_bounds(widget, draw_sink);

    let text = watermark.resolved_text();
    if text.trim().is_empty() {
        return;
    }

    let font_size = length_to_points(watermark.style.font_size);
    let text_width = estimate_legacy_text_width(&text, font_size);
    let (step_x, step_y) = watermark_repeat_step(text_width, font_size);
    let positions = watermark_tile_positions(
        widget.bounds.width.value,
        widget.bounds.height.value,
        watermark.repeat,
        step_x,
        step_y,
        font_size,
    );
    for position in positions {
        let x = LengthV1::points(
            widget.bounds.x.value + (widget.bounds.width.value / 2.0) + position.x,
        );
        let y = LengthV1::points(
            widget.bounds.y.value + (widget.bounds.height.value / 2.0) + position.y,
        );
        draw_sink.draw_text(&text, x, y, LengthV1::points(font_size));
    }
}

/// Renders one line using the stored line geometry.
fn render_legacy_line(
    line: &LineObjectV1,
    widget: &PageRenderWidgetV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) {
    // A line still needs a visible fallback frame so the page preview keeps a
    // stable placeholder shape even when the line itself is too thin to see.
    draw_legacy_widget_bounds(widget, draw_sink);
    draw_sink.draw_line(
        line.start.x,
        line.start.y,
        line.end.x,
        line.end.y,
        line.stroke.width,
    );
}

/// Renders one image frame using the stored image reference and frame bounds.
fn render_legacy_image_frame(
    image_frame: &ImageFrameObjectV1,
    widget: &PageRenderWidgetV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) {
    draw_legacy_widget_bounds(widget, draw_sink);
    draw_sink.draw_image(image_frame, widget.bounds.clone());
}

/// Renders one query-table frame using the stored columns and live query rows.
fn render_legacy_query_table(
    query_table: &QueryTableFrameObjectV1,
    context: &PageRenderContextV1,
    widget: &PageRenderWidgetV1,
    slice_context: &PageRenderWidgetSliceContextV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) -> Result<(), PageRenderError> {
    draw_legacy_widget_bounds(widget, draw_sink);

    let Some(query_result) = context.query_result(&query_table.query_key()) else {
        return Err(PageRenderError::new(format!(
            "Query result not found for query table '{}'",
            query_table.query_id
        )));
    };

    let page_width = widget.bounds.width.value;
    let page_height = widget.bounds.height.value;
    let column_slices = paginate_query_table_columns(&query_table.table.columns, page_width);
    let row_slice_count = query_table_row_slice_count(query_result.rows.len(), page_height);
    let total_page_count = query_table_total_page_count(
        &query_table.table.columns,
        &query_result.rows,
        page_width,
        page_height,
    );
    let column_slice_index = slice_context
        .column_slice_index()
        .min(column_slices.len().saturating_sub(1));
    let row_slice_index = slice_context
        .row_slice_index()
        .min(row_slice_count - 1);
    let page_columns = column_slices
        .get(column_slice_index)
        .map(|columns| columns.as_slice())
        .unwrap_or(&[]);
    let page_rows = query_table_rows_for_page_slice(&query_result.rows, page_height, row_slice_index);

    let rect = widget.bounds.clone();

    let header_height = 20.0;
    let row_height = 18.0;
    let footer_height = 16.0;
    let mut column_x = rect.x.value;
    for column in page_columns {
        let column_width = column.width.max(1.0);
        let header_rect = crate::state::RectV1::new(
            LengthV1::points(column_x),
            LengthV1::points(rect.y.value + rect.height.value - header_height),
            LengthV1::points(column_width),
            LengthV1::points(header_height),
        );
        draw_sink.draw_rect(header_rect.clone());
        draw_sink.draw_text(
            &column.label,
            LengthV1::points(header_rect.x.value + 3.0),
            LengthV1::points(header_rect.y.value + header_rect.height.value - 4.0),
            LengthV1::points(12.0),
        );
        column_x += column_width;
    }

    // The same formatting path as the page renderer: application defaults plus column overrides.
    let app_formats = crate::formatting::app_formats();
    let formatters: Vec<crate::formatting::ColumnFormatter> = page_columns
        .iter()
        .enumerate()
        .map(|(offset, column)| {
            crate::ui::workspace::page_layout::common::column_text::column_formatter(
                &app_formats,
                column,
                offset,
                Some(query_result),
            )
        })
        .collect();
    let mut row_top = rect.y.value + rect.height.value - header_height;
    for row in page_rows {
        row_top -= row_height;
        let mut cell_x = rect.x.value;
        for (column_offset, column) in page_columns.iter().enumerate() {
            let column_width = column.width.max(1.0);
            let body_rect = crate::state::RectV1::new(
                LengthV1::points(cell_x),
                LengthV1::points(row_top),
                LengthV1::points(column_width),
                LengthV1::points(row_height),
            );
            draw_sink.draw_rect(body_rect.clone());

            let cell_text = crate::ui::workspace::page_layout::common::column_text::body_cell_text(
                column,
                column_offset,
                row,
                &formatters[column_offset],
            );
            draw_sink.draw_text(
                &cell_text,
                LengthV1::points(body_rect.x.value + 3.0),
                LengthV1::points(body_rect.y.value + body_rect.height.value - 4.0),
                LengthV1::points(12.0),
            );
            cell_x += column_width;
        }
    }

    let footer_text = format!(
        "{} page {} / {}",
        context.display_label(),
        slice_context.target().page_index + 1,
        total_page_count
    );
    draw_sink.draw_text(
        &footer_text,
        LengthV1::points(rect.x.value + 4.0),
        LengthV1::points(rect.y.value + footer_height - 4.0),
        LengthV1::points(12.0),
    );

    Ok(())
}

/// Draws the widget bounds so the fallback renderer always has a visible frame.
fn draw_legacy_widget_bounds(
    widget: &PageRenderWidgetV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) {
    draw_sink.draw_rect(widget.bounds.clone());
}

/// Estimates a width for one watermark string so the tile grid stays stable in fallback rendering.
fn estimate_legacy_text_width(text: &str, font_size: f64) -> f64 {
    (text.chars().count() as f64 * font_size * 0.6).max(font_size)
}

/// Error type for widget rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct PageRenderError {
    message: String,
}

impl PageRenderError {
    /// Creates a new render error with the given message.
    pub fn new(message: impl Into<String>) -> Self {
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

#[cfg(test)]
mod tests {
    use super::super::render_target::PageRenderTargetV1;
    use super::super::widget_render_contract::PageRenderDrawOperationV1;
    use super::super::widget_render_contract::PageRenderDrawSinkRecordingV1;
    use super::*;
    use crate::state::{
        CurrentDateObjectV1, ImageFitModeV1, ImageFrameObjectV1, ImageLinkPathV1, ImagePathRootV1,
        ImageSourceV1, LengthV1, LineObjectV1, PageObjectKindV1, QueryResult, QueryTableColumnV1,
        QueryTableFrameObjectV1, QueryTableObjectV1, RectV1, ResultCell, ResultColumn, ResultRow,
        TextFrameObjectV1, TextRunV1, WatermarkObjectV1, WatermarkPresetV1,
    };

    /// A test widget that records its render calls.
    struct TestWidgetV1 {
        name: String,
    }

    impl TestWidgetV1 {
        fn new(name: impl Into<String>) -> Self {
            Self { name: name.into() }
        }
    }

    impl PageRenderableWidgetV1 for TestWidgetV1 {
        fn render(
            &self,
            _context: &PageRenderContextV1,
            _slice_context: &PageRenderWidgetSliceContextV1,
            draw_sink: &mut dyn PageRenderDrawSinkV1,
        ) {
            draw_sink.draw_text(
                &format!("Rendered by {}", self.name),
                LengthV1::points(10.0),
                LengthV1::points(10.0),
                LengthV1::points(12.0),
            );
        }
    }

    /// Builds a shared render context and slice context for the legacy bridge tests.
    fn legacy_test_context(
        query_results_by_query_id: HashMap<String, QueryResult>,
    ) -> (PageRenderContextV1, PageRenderWidgetSliceContextV1) {
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test Report".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id,
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: crate::state::PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target.clone());
        let slice_context = PageRenderWidgetSliceContextV1::new(target, "widget-1", 0, 1, 0, 1);
        (context, slice_context)
    }

    /// Builds one simple widget record for legacy bridge tests.
    fn legacy_widget(
        kind: PageRenderWidgetKindV1,
        source: crate::state::PageObjectKindV1,
    ) -> PageRenderWidgetV1 {
        PageRenderWidgetV1 {
            object_id: "widget-1".to_string(),
            z_index: 0,
            kind,
            bounds: RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(240.0),
                LengthV1::points(120.0),
            ),
            editable: true,
            source: source.into(),
            page_count: 1,
            page_index: 0,
        }
    }

    #[test]
    fn widget_dispatch_uses_the_registered_renderer_when_available() {
        // Create a minimal context for testing
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: crate::state::PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);
        let slice_context = PageRenderWidgetSliceContextV1::new(
            PageRenderTargetV1::new("page-1", 0, 0),
            "widget-1",
            0, // column_slice_index
            1, // column_slice_count
            0, // row_slice_index
            1, // row_slice_count
        );

        // Create registry with test renderer
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(TestWidgetV1::new("test-renderer")),
        );

        // Create widget
        let widget = PageRenderWidgetV1 {
            object_id: "widget-1".to_string(),
            z_index: 0,
            kind: PageRenderWidgetKindV1::TextFrame,
            bounds: RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(100.0),
                LengthV1::points(50.0),
            ),
            editable: true,
            source: crate::state::PageObjectKindV1::TextFrame(Default::default()).into(),
            page_count: 1,
            page_index: 0,
        };

        // Render using registry
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_widget(&registry, &widget, &context, &slice_context, &mut sink);

        assert!(result.is_ok());
        assert_eq!(sink.operations().len(), 1);
        assert!(matches!(
            sink.operations()[0],
            PageRenderDrawOperationV1::Text { .. }
        ));
    }

    #[test]
    fn widget_dispatch_uses_the_legacy_fallback_for_unregistered_widgets() {
        // Create a minimal context for testing
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: crate::state::PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);
        let slice_context = PageRenderWidgetSliceContextV1::new(
            PageRenderTargetV1::new("page-1", 0, 0),
            "widget-1",
            0, // column_slice_index
            1, // column_slice_count
            0, // row_slice_index
            1, // row_slice_count
        );

        // Create empty registry (no renderers registered)
        let registry = PageRenderableWidgetRegistryV1::new();

        // Create widget with a kind that has no legacy implementation
        let widget = PageRenderWidgetV1 {
            object_id: "widget-1".to_string(),
            z_index: 0,
            kind: PageRenderWidgetKindV1::Watermark, // Not registered, no legacy implementation
            bounds: RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(100.0),
                LengthV1::points(50.0),
            ),
            editable: true,
            source: crate::state::PageObjectKindV1::Watermark(crate::state::WatermarkObjectV1 {
                preset: crate::state::WatermarkPresetV1::Confidential,
                text: Some("Test".to_string()),
                style: Default::default(),
                repeat: false,
            }).into(),
            page_count: 1,
            page_index: 0,
        };

        // Render with legacy fallback - should succeed since we have legacy implementation for Watermark
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        );

        assert!(
            result.is_ok(),
            "Legacy fallback should work for Watermark widget"
        );
        let operations = sink.operations();
        assert!(
            !operations.is_empty(),
            "Should have generated draw operations"
        );
    }

    #[test]
    fn widget_dispatch_returns_an_error_when_no_legacy_renderer_exists() {
        let (context, slice_context) = legacy_test_context(HashMap::new());

        // Create registry with test renderer for a different kind.
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(TestWidgetV1::new("test-renderer")),
        );

        // Query tables are the legacy bridge kind that should fail when the
        // live result payload is missing because there is no data to render.
        let widget = legacy_widget(
            PageRenderWidgetKindV1::QueryTable,
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                query_id: "6246ebab-6896-5c38-a472-52baa6f9492c".to_string(),
                table: QueryTableObjectV1 {
header_height:  crate::state::DEFAULT_TABLE_HEADER_HEIGHT_POINTS, row_height: crate::state::DEFAULT_TABLE_ROW_HEIGHT_POINTS,
borders: Default::default(), background_color: None,
                    columns: vec![QueryTableColumnV1 {
format: Default::default(),
                        id: "col-1".to_string(),
                        source: crate::state::QueryColumnSourceV1::Field {
                            source_id: None,
                            name: "alpha".to_string(),
                        },
                        label: "Alpha".to_string(),
                        visible: true,
                        original_name: Some("alpha".to_string()),
                        last_seen_name: Some("alpha".to_string()),
                        expression_signature: None,
                        last_seen_index: Some(0),
                        header_style: Default::default(),
                        body_style: Default::default(),
                        width: 60.0,
                    }],
                },
            }),
        );

        // Render should fail because the registry path has no renderer for
        // the query-table kind and this test intentionally skips the fallback
        // bridge.
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_widget(&registry, &widget, &context, &slice_context, &mut sink);

        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("No renderer registered"));
    }

    #[test]
    fn widget_dispatch_rejects_unknown_widget_kinds_without_backend_types() {
        // Create a minimal context for testing
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: crate::state::PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);
        let slice_context = PageRenderWidgetSliceContextV1::new(
            PageRenderTargetV1::new("page-1", 0, 0),
            "widget-1",
            0, // column_slice_index
            1, // column_slice_count
            0, // row_slice_index
            1, // row_slice_count
        );

        // Create registry with test renderer for a different kind
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(TestWidgetV1::new("test-renderer")),
        );

        // Create widget with unknown kind
        let widget = PageRenderWidgetV1 {
            object_id: "widget-1".to_string(),
            z_index: 0,
            kind: PageRenderWidgetKindV1::Watermark, // Not registered
            bounds: RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(100.0),
                LengthV1::points(50.0),
            ),
            editable: true,
            source: crate::state::PageObjectKindV1::Watermark(crate::state::WatermarkObjectV1 {
                preset: crate::state::WatermarkPresetV1::Confidential,
                text: Some("Test".to_string()),
                style: Default::default(),
                repeat: false,
            }).into(),
            page_count: 1,
            page_index: 0,
        };

        // Render should fail with error
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_widget(&registry, &widget, &context, &slice_context, &mut sink);

        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("No renderer registered"));
    }

    /// Confirms the fallback mechanism keeps existing widget paths available
    #[test]
    fn preview_legacy_fallback_keeps_existing_widget_paths_available() {
        // Create a minimal context for testing
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: crate::state::PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);
        let slice_context = PageRenderWidgetSliceContextV1::new(
            PageRenderTargetV1::new("page-1", 0, 0),
            "widget-1",
            0,
            1,
            0,
            1,
        );

        // Create registry with test renderer
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(TestWidgetV1::new("fallback-test-renderer")),
        );

        // Create widget with registered kind
        let widget = PageRenderWidgetV1 {
            object_id: "widget-1".to_string(),
            z_index: 0,
            kind: PageRenderWidgetKindV1::TextFrame,
            bounds: RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(100.0),
                LengthV1::points(50.0),
            ),
            editable: true,
            source: crate::state::PageObjectKindV1::TextFrame(Default::default()).into(),
            page_count: 1,
            page_index: 0,
        };

        // Render with fallback - should use registry since widget is registered
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        );

        assert!(result.is_ok());
        assert_eq!(sink.operations().len(), 1);
    }

    /// Confirms the fallback mechanism keeps existing widget paths available
    #[test]
    fn pdf_legacy_fallback_keeps_existing_widget_paths_available() {
        // Same test as above but verifies PDF adapter compatibility
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: crate::state::PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);
        let slice_context = PageRenderWidgetSliceContextV1::new(
            PageRenderTargetV1::new("page-1", 0, 0),
            "widget-1",
            0,
            1,
            0,
            1,
        );

        // Create registry with test renderer
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(TestWidgetV1::new("pdf-fallback-test-renderer")),
        );

        // Create widget with registered kind
        let widget = PageRenderWidgetV1 {
            object_id: "widget-1".to_string(),
            z_index: 0,
            kind: PageRenderWidgetKindV1::TextFrame,
            bounds: RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(100.0),
                LengthV1::points(50.0),
            ),
            editable: true,
            source: crate::state::PageObjectKindV1::TextFrame(Default::default()).into(),
            page_count: 1,
            page_index: 0,
        };

        // Render with fallback - should use registry since widget is registered
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        );

        assert!(result.is_ok());
        assert_eq!(sink.operations().len(), 1);
    }

    /// Confirms legacy paths remain usable for unmigrated widgets
    #[test]
    fn legacy_preview_and_pdf_paths_remain_usable_for_unmigrated_widgets() {
        let (context, slice_context) = legacy_test_context(HashMap::new());

        // Create empty registry (no renderers registered)
        let registry = PageRenderableWidgetRegistryV1::new();

        // Create widget with a kind that has no legacy implementation
        let widget = PageRenderWidgetV1 {
            object_id: "widget-1".to_string(),
            z_index: 0,
            kind: PageRenderWidgetKindV1::Watermark,
            bounds: RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(100.0),
                LengthV1::points(50.0),
            ),
            editable: true,
            source: crate::state::PageObjectKindV1::Watermark(crate::state::WatermarkObjectV1 {
                preset: crate::state::WatermarkPresetV1::Confidential,
                text: Some("Test".to_string()),
                style: Default::default(),
                repeat: false,
            }).into(),
            page_count: 1,
            page_index: 0,
        };

        // Render with fallback - should succeed since we have legacy implementation for Watermark
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        );

        // The fallback path should succeed for Watermark
        assert!(
            result.is_ok(),
            "Legacy fallback should work for Watermark widget"
        );
        let operations = sink.operations();
        assert!(
            !operations.is_empty(),
            "Should have generated draw operations"
        );
    }

    #[test]
    fn widget_dispatch_legacy_fallback_renders_text_frame_content() {
        let (context, slice_context) = legacy_test_context(HashMap::new());
        let registry = PageRenderableWidgetRegistryV1::new();
        let text_frame = TextFrameObjectV1 {
            runs: vec![
                TextRunV1::Literal {
                    value: "Hello ".to_string(),
                },
                TextRunV1::ReportTitle,
                TextRunV1::Literal {
                    value: " page ".to_string(),
                },
                TextRunV1::PageNumber { format: Default::default(), include_set_name: false, include_total: false },
                TextRunV1::Literal {
                    value: " on ".to_string(),
                },
                TextRunV1::GeneratedDate { format: None },
            ],
            style: Default::default(),
            background_color: None,
            border: None,
            overflow: Default::default(),
        };
        let widget = legacy_widget(
            PageRenderWidgetKindV1::TextFrame,
            PageObjectKindV1::TextFrame(text_frame.clone()),
        );
        let expected = text_frame.render_plain_text(&TextRenderContextV1 {
page_label: None,
page_set_name: None,
            report_title: context.report_title.clone(),
            generated_date: legacy_generated_date_text(),
            sequence_number: 0,
            total_sequence: 0,
            total_pages: 0,
            page_number: context.page_index + 1,
        });

        let mut sink = PageRenderDrawSinkRecordingV1::new();
        render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        )
        .unwrap();

        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Text { text, .. } if text == &expected
        )));
        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Rect(rect) if rect == &widget.bounds
        )));
    }

    #[test]
    fn widget_dispatch_legacy_fallback_renders_current_date_content() {
        let (context, slice_context) = legacy_test_context(HashMap::new());
        let registry = PageRenderableWidgetRegistryV1::new();
        let current_date = CurrentDateObjectV1::new(Some("YYYY-MM-DD HH:mm".to_string()));
        let widget = legacy_widget(
            PageRenderWidgetKindV1::CurrentDate,
            PageObjectKindV1::CurrentDate(current_date.clone()),
        );
        let expected = legacy_current_date_text(&current_date.format);

        let mut sink = PageRenderDrawSinkRecordingV1::new();
        render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        )
        .unwrap();

        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Text { text, .. } if text == &expected
        )));
        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Rect(rect) if rect == &widget.bounds
        )));
    }

    #[test]
    fn widget_dispatch_legacy_fallback_renders_watermark_content() {
        let (context, slice_context) = legacy_test_context(HashMap::new());
        let registry = PageRenderableWidgetRegistryV1::new();
        let watermark = WatermarkObjectV1 {
            preset: WatermarkPresetV1::Custom,
            text: Some("Legacy Watermark".to_string()),
            style: Default::default(),
            repeat: false,
        };
        let widget = legacy_widget(
            PageRenderWidgetKindV1::Watermark,
            PageObjectKindV1::Watermark(watermark.clone()),
        );
        let expected = watermark.resolved_text();

        let mut sink = PageRenderDrawSinkRecordingV1::new();
        render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        )
        .unwrap();

        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Text { text, .. } if text == &expected
        )));
        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Rect(rect) if rect == &widget.bounds
        )));
    }

    #[test]
    fn widget_dispatch_legacy_fallback_renders_line_content() {
        let (context, slice_context) = legacy_test_context(HashMap::new());
        let registry = PageRenderableWidgetRegistryV1::new();
        let line = LineObjectV1::horizontal(
            LengthV1::points(42.0),
            LengthV1::points(12.0),
            LengthV1::points(180.0),
            crate::state::StrokeV1 {
                color: "#000000".to_string(),
                width: LengthV1::points(2.0),
                dash: Default::default(),
                dash_length: None,
                alpha: 255,
            },
        );
        let widget = legacy_widget(
            PageRenderWidgetKindV1::Line,
            PageObjectKindV1::Line(line.clone()),
        );

        let mut sink = PageRenderDrawSinkRecordingV1::new();
        render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        )
        .unwrap();

        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Line {
                x1,
                y1,
                x2,
                y2,
                line_width,
            } if *x1 == line.start.x
                && *y1 == line.start.y
                && *x2 == line.end.x
                && *y2 == line.end.y
                && *line_width == line.stroke.width
        )));
        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Rect(rect) if rect == &widget.bounds
        )));
    }

    #[test]
    fn widget_dispatch_legacy_fallback_renders_image_frame_content() {
        let (context, slice_context) = legacy_test_context(HashMap::new());
        let registry = PageRenderableWidgetRegistryV1::new();
        let image_frame = ImageFrameObjectV1 {
            asset_id: None,
            source: ImageSourceV1::Linked {
                path: ImageLinkPathV1::Absolute {
                    root: ImagePathRootV1::Posix,
                    components: vec!["tmp".into(), "fallback-image.png".into()],
                },
            },
            background_color: Some("#ffffff".to_string()),
            opacity_percent: 100,
            fit_mode: ImageFitModeV1::Contain,
            render: Default::default(),
        };
        let widget = legacy_widget(
            PageRenderWidgetKindV1::ImageFrame,
            PageObjectKindV1::ImageFrame(image_frame.clone()),
        );

        let mut sink = PageRenderDrawSinkRecordingV1::new();
        render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        )
        .unwrap();

        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Image { image, rect } if image == &image_frame && rect == &widget.bounds
        )));
        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Rect(rect) if rect == &widget.bounds
        )));
    }

    #[test]
    fn widget_dispatch_legacy_fallback_renders_query_table_content() {
        let mut query_results_by_query_id = HashMap::new();
        query_results_by_query_id.insert(
            "fa86d855-fc54-596f-8fff-b89821203a66".to_string(),
            QueryResult {
                columns: vec![
                    ResultColumn::new("alpha".to_string(), None),
                    ResultColumn::new("beta".to_string(), None),
                ],
                rows: vec![
                    ResultRow {
                        values: vec![
                            ResultCell::value("one".to_string()),
                            ResultCell::value("two".to_string()),
                        ],
                    },
                    ResultRow {
                        values: vec![
                            ResultCell::value("three".to_string()),
                            ResultCell::value("four".to_string()),
                        ],
                    },
                ].into(),
                row_count: 2,
            },
        );
        let (context, slice_context) = legacy_test_context(query_results_by_query_id);
        let registry = PageRenderableWidgetRegistryV1::new();
        let query_table = QueryTableFrameObjectV1 {
            query_id: "fa86d855-fc54-596f-8fff-b89821203a66".to_string(),
            table: QueryTableObjectV1 {
header_height:  crate::state::DEFAULT_TABLE_HEADER_HEIGHT_POINTS, row_height: crate::state::DEFAULT_TABLE_ROW_HEIGHT_POINTS,
borders: Default::default(), background_color: None,
                columns: vec![
                    QueryTableColumnV1 {
format: Default::default(),
                        id: "col-1".to_string(),
                        source: crate::state::QueryColumnSourceV1::Field {
                            source_id: None,
                            name: "alpha".to_string(),
                        },
                        label: "Alpha".to_string(),
                        visible: true,
                        original_name: Some("alpha".to_string()),
                        last_seen_name: Some("alpha".to_string()),
                        expression_signature: None,
                        last_seen_index: Some(0),
                        header_style: Default::default(),
                        body_style: Default::default(),
                        width: 80.0,
                    },
                    QueryTableColumnV1 {
format: Default::default(),
                        id: "col-2".to_string(),
                        source: crate::state::QueryColumnSourceV1::Field {
                            source_id: None,
                            name: "beta".to_string(),
                        },
                        label: "Beta".to_string(),
                        visible: true,
                        original_name: Some("beta".to_string()),
                        last_seen_name: Some("beta".to_string()),
                        expression_signature: None,
                        last_seen_index: Some(1),
                        header_style: Default::default(),
                        body_style: Default::default(),
                        width: 80.0,
                    },
                ],
            },
        };
        let widget = legacy_widget(
            PageRenderWidgetKindV1::QueryTable,
            PageObjectKindV1::QueryTable(query_table.clone()),
        );

        let mut sink = PageRenderDrawSinkRecordingV1::new();
        render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        )
        .unwrap();

        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Text { text, .. } if text == "Alpha"
        )));
        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Rect(rect) if rect == &widget.bounds
        )));
        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Text { text, .. } if text == "one"
        )));
        assert!(sink.operations().iter().any(|operation| matches!(
            operation,
            PageRenderDrawOperationV1::Text { text, .. } if text == "Page 1 page 1 / 1"
                || text == "Page 1 page 1 / 1"
        )));
    }
}
