//! Integration tests for the shared renderer contract.

use super::page_renderer::{render_page_layout_target, WidgetRenderer, WidgetRendererRegistry};
use super::render_context::PageRenderContextV1;
use super::render_target::{page_render_page_for_target, page_render_targets_for_plan, validate_page_render_target, PageRenderTargetV1};
use super::widget_render_contract::{PageRenderDrawOperationV1, PageRenderDrawSinkV1};
use crate::state::{ImageFrameObjectV1, LengthV1, RectV1};
use crate::ui::workspace::page_layout::renderer::render_plan::{PageRenderWidgetKindV1, PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetV1};

/// Dummy widget renderer for testing.
pub(crate) struct DummyWidgetRendererV1;

impl WidgetRenderer for DummyWidgetRendererV1 {
    fn render(
        &self,
        _context: &PageRenderContextV1,
        _slice_context: &super::widget_slice_context::PageRenderWidgetSliceContextV1,
        draw_sink: &mut dyn PageRenderDrawSinkV1,
    ) {
        // Dummy implementation - just draw a rectangle
        draw_sink.draw_rect(RectV1::new(
            LengthV1::points(0.0),
            LengthV1::points(0.0),
            LengthV1::points(100.0),
            LengthV1::points(100.0),
        ));
    }
}

/// Recording draw sink that captures all operations.
pub(crate) struct RecordingDrawSinkV1 {
    operations: Vec<PageRenderDrawOperationV1>,
}

impl RecordingDrawSinkV1 {
    /// Creates a new recording draw sink.
    pub(crate) fn new() -> Self {
        Self {
            operations: Vec::new(),
        }
    }

    /// Returns the recorded operations.
    pub(crate) fn operations(&self) -> &[PageRenderDrawOperationV1] {
        &self.operations
    }
}

impl PageRenderDrawSinkV1 for RecordingDrawSinkV1 {
    fn set_clip_rect(&mut self, rect: RectV1) {
        self.operations.push(PageRenderDrawOperationV1::ClipRect(rect));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_renderer_contract_rejects_invalid_targets_before_widget_rendering() {
        // Create a plan with one page
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![
                crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        // Invalid page ID
        let invalid_target = PageRenderTargetV1::new("page-999", 0, 0);
        assert!(validate_page_render_target(&plan, &invalid_target).is_err());
        assert!(page_render_page_for_target(&plan, &invalid_target).is_err());

        // Invalid continuation index
        let invalid_target = PageRenderTargetV1::new("page-1", 0, 5);
        assert!(validate_page_render_target(&plan, &invalid_target).is_err());
        assert!(page_render_page_for_target(&plan, &invalid_target).is_err());
    }

    #[test]
    fn shared_renderer_contract_builds_page_and_slice_contexts_for_one_target() {
        // Create a plan with one page
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![
                crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);

        // Validate the target
        assert!(validate_page_render_target(&plan, &target).is_ok());

        // Get the page for the target
        let page = page_render_page_for_target(&plan, &target).unwrap();
        assert_eq!(page.page_id, "page-1");
        assert_eq!(page.page_index, 0);

        // Build the render context
        let context = PageRenderContextV1::from_plan_page_target(&plan, page, target.clone());
        assert_eq!(context.target.page_index, 0);
        assert_eq!(context.target.continuation_index, 0);

        // Build the slice context
        let slice_context = crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1::new(
            target,
            "widget-1",
            0,  // column_slice_index
            1,  // column_slice_count
            0,  // row_slice_index
            1,  // row_slice_count
        );
        assert_eq!(slice_context.column_slice_index(), 0);
        assert_eq!(slice_context.row_slice_index(), 0);
        assert_eq!(slice_context.column_slice_count(), 1);
        assert_eq!(slice_context.row_slice_count(), 1);
    }

    #[test]
    fn shared_renderer_contract_routes_widgets_through_the_registry_and_recording_sink() {
        // Create a plan with one widget
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![
                crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![
                        crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetV1 {
                            object_id: "widget-1".to_string(),
                            z_index: 0,
                            kind: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetKindV1::TextFrame,
                            bounds: RectV1::new(
                                LengthV1::points(0.0),
                                LengthV1::points(0.0),
                                LengthV1::points(100.0),
                                LengthV1::points(100.0),
                            ),
                            editable: true,
                            source: crate::state::PageObjectKindV1::TextFrame(Default::default()),
                            page_count: 1,
                            page_index: 0,
                        },
                    ],
                },
            ],
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);

        // Create registry with dummy renderer
        let mut registry = WidgetRendererRegistry::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(DummyWidgetRendererV1),
        );

        // Create recording sink
        let mut sink = RecordingDrawSinkV1::new();

        // Render
        render_page_layout_target(&plan, target, &registry, &mut sink);

        // Verify the widget was rendered
        let ops = sink.operations();
        assert!(ops.len() >= 1);
        matches!(ops[0], PageRenderDrawOperationV1::Rect(_));
    }
}
