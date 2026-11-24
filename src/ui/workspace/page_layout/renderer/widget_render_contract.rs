//! Widget render contract and backend-neutral draw sink.

use crate::state::{ImageFrameObjectV1, LengthV1, RectV1};

use super::render_context::PageRenderContextV1;
use super::widget_slice_context::PageRenderWidgetSliceContextV1;

/// A widget that can be rendered using the shared render contract.
///
/// Widgets implement this trait to render themselves using the shared
/// renderer context and slice context. The trait is backend-neutral
/// and does not expose any backend-specific types.
pub trait PageRenderableWidgetV1 {
    /// Renders the widget using the provided context and draw sink.
    ///
    /// # Arguments
    ///
    /// * `context` - The page render context containing report-level data.
    /// * `slice_context` - The widget slice context for overflow widgets.
    /// * `draw_sink` - The draw sink to emit rendering operations.
    fn render(
        &self,
        context: &PageRenderContextV1,
        slice_context: &PageRenderWidgetSliceContextV1,
        draw_sink: &mut dyn PageRenderDrawSinkV1,
    );
}

/// Backend-neutral draw sink for widget rendering.
///
/// The draw sink provides a small set of abstract drawing operations
/// that widgets can use to emit rendering work without naming backend-specific
/// types like Cairo, pdf-writer, GTK, or texture types.
pub trait PageRenderDrawSinkV1 {
    /// Sets the clipping region for subsequent drawing operations.
    ///
    /// # Arguments
    ///
    /// * `rect` - The clipping rectangle in page coordinates.
    #[cfg_attr(not(test), allow(dead_code))]
    fn set_clip_rect(&mut self, rect: RectV1);

    /// Draws a text string at the specified position.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to draw.
    /// * `x` - X position in page coordinates.
    /// * `y` - Y position in page coordinates.
    /// * `font_size` - Font size in points.
    fn draw_text(&mut self, text: &str, x: LengthV1, y: LengthV1, font_size: LengthV1);

    /// Draws a line from (x1, y1) to (x2, y2).
    ///
    /// # Arguments
    ///
    /// * `x1` - Starting X position in page coordinates.
    /// * `y1` - Starting Y position in page coordinates.
    /// * `x2` - Ending X position in page coordinates.
    /// * `y2` - Ending Y position in page coordinates.
    /// * `line_width` - Line width in page coordinates.
    fn draw_line(
        &mut self,
        x1: LengthV1,
        y1: LengthV1,
        x2: LengthV1,
        y2: LengthV1,
        line_width: LengthV1,
    );

    /// Draws a filled rectangle.
    ///
    /// # Arguments
    ///
    /// * `rect` - The rectangle to draw in page coordinates.
    fn draw_rect(&mut self, rect: RectV1);

    /// Draws an image at the specified position and size.
    ///
    /// # Arguments
    ///
    /// * `image` - The image frame object containing the image reference.
    /// * `rect` - The rectangle to draw the image in page coordinates.
    fn draw_image(&mut self, image: &ImageFrameObjectV1, rect: RectV1);
}

/// A recording draw sink that captures abstract draw calls for testing.
///
/// This implementation records all draw operations in memory without
/// requiring any backend-specific types. It is used for testing the
/// widget render contract without a real backend.
#[derive(Debug, Clone, Default)]
pub struct PageRenderDrawSinkRecordingV1 {
    /// The sequence of recorded draw operations.
    pub(crate) operations: Vec<PageRenderDrawOperationV1>,
}

impl PageRenderDrawSinkRecordingV1 {
    /// Creates a new recording draw sink.
    pub fn new() -> Self {
        Self {
            operations: Vec::new(),
        }
    }

    /// Returns the recorded operations.
    pub fn operations(&self) -> &[PageRenderDrawOperationV1] {
        &self.operations
    }
}

impl PageRenderDrawSinkV1 for PageRenderDrawSinkRecordingV1 {
    #[cfg_attr(not(test), allow(dead_code))]
    fn set_clip_rect(&mut self, rect: RectV1) {
        self.operations
            .push(PageRenderDrawOperationV1::ClipRect(rect));
    }

    fn draw_text(&mut self, text: &str, x: LengthV1, y: LengthV1, font_size: LengthV1) {
        self.operations.push(PageRenderDrawOperationV1::Text {
            text: text.to_string(),
            x,
            y,
            font_size,
        });
    }

    fn draw_line(
        &mut self,
        x1: LengthV1,
        y1: LengthV1,
        x2: LengthV1,
        y2: LengthV1,
        line_width: LengthV1,
    ) {
        self.operations.push(PageRenderDrawOperationV1::Line {
            x1,
            y1,
            x2,
            y2,
            line_width,
        });
    }

    fn draw_rect(&mut self, rect: RectV1) {
        self.operations.push(PageRenderDrawOperationV1::Rect(rect));
    }

    fn draw_image(&mut self, image: &ImageFrameObjectV1, rect: RectV1) {
        self.operations.push(PageRenderDrawOperationV1::Image {
            image: image.clone(),
            rect,
        });
    }
}

/// One recorded draw operation from the recording sink.
#[derive(Debug, Clone, PartialEq)]
pub enum PageRenderDrawOperationV1 {
    /// A clipping region was set.
    #[cfg_attr(not(test), allow(dead_code))]
    ClipRect(RectV1),
    /// Text was drawn.
    Text {
        /// The text string.
        text: String,
        /// X position.
        x: LengthV1,
        /// Y position.
        y: LengthV1,
        /// Font size.
        font_size: LengthV1,
    },
    /// A line was drawn.
    Line {
        /// Starting X position.
        x1: LengthV1,
        /// Starting Y position.
        y1: LengthV1,
        /// Ending X position.
        x2: LengthV1,
        /// Ending Y position.
        y2: LengthV1,
        /// Line width.
        line_width: LengthV1,
    },
    /// A rectangle was drawn.
    Rect(RectV1),
    /// An image was drawn.
    Image {
        /// The image frame object.
        image: ImageFrameObjectV1,
        /// The rectangle to draw the image in.
        rect: RectV1,
    },
}

/// A dummy widget for testing the render contract.
#[cfg(test)]
#[derive(Debug, Clone, Default)]
pub struct DummyWidgetV1 {
    /// The text to render.
    text: String,
}

#[cfg(test)]
impl DummyWidgetV1 {
    /// Creates a new dummy widget with the specified text.
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

#[cfg(test)]
impl PageRenderableWidgetV1 for DummyWidgetV1 {
    fn render(
        &self,
        _context: &PageRenderContextV1,
        _slice_context: &PageRenderWidgetSliceContextV1,
        draw_sink: &mut dyn PageRenderDrawSinkV1,
    ) {
        // Dummy widget just draws its text at a fixed position
        draw_sink.draw_text(
            &self.text,
            LengthV1::points(10.0),
            LengthV1::points(10.0),
            LengthV1::points(12.0),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::workspace::page_layout::renderer::render_target::PageRenderTargetV1;

    #[test]
    fn page_render_widget_contract_accepts_backend_neutral_context() {
        // Create a minimal plan and page for context construction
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
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        // This test compiles if the contract accepts the context types
        let _ = (context, slice_context, sink);
    }

    #[test]
    fn page_render_widget_contract_can_be_implemented_by_a_dummy_widget() {
        // Create a minimal plan and page for context construction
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
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        let widget = DummyWidgetV1::new("Hello, World!");

        widget.render(&context, &slice_context, &mut sink);

        assert_eq!(sink.operations().len(), 1);
        assert!(matches!(
            sink.operations()[0],
            PageRenderDrawOperationV1::Text { .. }
        ));
    }

    #[test]
    fn page_render_draw_sink_can_record_abstract_draw_calls_without_backend_types() {
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        sink.set_clip_rect(RectV1::new(
            LengthV1::points(0.0),
            LengthV1::points(0.0),
            LengthV1::points(100.0),
            LengthV1::points(100.0),
        ));
        sink.draw_text(
            "Test",
            LengthV1::points(10.0),
            LengthV1::points(20.0),
            LengthV1::points(12.0),
        );
        sink.draw_line(
            LengthV1::points(0.0),
            LengthV1::points(0.0),
            LengthV1::points(100.0),
            LengthV1::points(100.0),
            LengthV1::points(1.0),
        );
        sink.draw_rect(RectV1::new(
            LengthV1::points(10.0),
            LengthV1::points(10.0),
            LengthV1::points(50.0),
            LengthV1::points(50.0),
        ));

        assert_eq!(sink.operations().len(), 4);
        assert!(matches!(
            sink.operations()[0],
            PageRenderDrawOperationV1::ClipRect(_)
        ));
        assert!(matches!(
            sink.operations()[1],
            PageRenderDrawOperationV1::Text { .. }
        ));
        assert!(matches!(
            sink.operations()[2],
            PageRenderDrawOperationV1::Line { .. }
        ));
        assert!(matches!(
            sink.operations()[3],
            PageRenderDrawOperationV1::Rect(_)
        ));
    }
}
