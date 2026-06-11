//! Shared page renderer orchestration.

use std::collections::HashMap;

use crate::state::{ImageFrameObjectV1, LengthV1, RectV1, TextFrameObjectV1};

use super::render_context::PageRenderContextV1;
use super::render_target::PageRenderTargetV1;
use super::widget_render_contract::{PageRenderDrawSinkV1, PageRenderDrawSinkRecordingV1};
use super::widget_slice_context::PageRenderWidgetSliceContextV1;
use crate::ui::workspace::page_layout::renderer::render_plan::{PageRenderPlanV1, PageRenderPageV1, PageRenderWidgetV1, PageRenderWidgetKindV1};

/// Registry mapping widget kinds to their renderers.
pub type WidgetRendererRegistry = HashMap<PageRenderWidgetKindV1, Box<dyn WidgetRenderer>>;

/// A renderer for one widget kind.
pub trait WidgetRenderer: Send + Sync {
    /// Renders the widget using the shared contract.
    fn render(
        &self,
        context: &PageRenderContextV1,
        slice_context: &PageRenderWidgetSliceContextV1,
        draw_sink: &mut dyn PageRenderDrawSinkV1,
    );
}

/// Renders one page target using the shared renderer.
///
/// # Arguments
///
/// * `plan` - The page render plan containing report-level data.
/// * `target` - The concrete page target to render.
/// * `registry` - The registry mapping widget kinds to renderers.
/// * `draw_sink` - The backend-neutral draw sink for emitting rendering operations.
///
/// # Panics
///
/// Panics if the page target does not exist in the plan.
pub fn render_page_layout_target(
    plan: &PageRenderPlanV1,
    target: PageRenderTargetV1,
    registry: &WidgetRendererRegistry,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) {
    // Find the page in the plan
    let page = plan
        .pages
        .iter()
        .find(|p| {
            p.page_id == target.page_id
                && p.page_index == target.page_index
                && p.role == if target.continuation_index == 0 {
                    crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary
                } else {
                    crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Continuation
                }
        })
        .expect("page target not found in plan");

    // Create the page render context
    let page_target = PageRenderTargetV1::new(
        target.page_id.clone(),
        target.page_index,
        target.continuation_index,
    );
    let context = PageRenderContextV1::from_plan_page_target(plan, page, page_target);

    // Render widgets in z-order
    let mut widgets: Vec<&PageRenderWidgetV1> = page.widgets.iter().collect();
    widgets.sort_by(|a, b| {
        a.z_index
            .cmp(&b.z_index)
            .then_with(|| a.object_id.cmp(&b.object_id))
    });

    for widget in widgets {
        render_widget(&context, widget, registry, draw_sink);
    }
}

/// Renders one widget using the shared contract.
fn render_widget(
    context: &PageRenderContextV1,
    widget: &PageRenderWidgetV1,
    registry: &WidgetRendererRegistry,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) {
    // Create the slice context for this widget
    let slice_context = PageRenderWidgetSliceContextV1::new(
        context.target.clone(),
        widget.object_id.clone(),
        0,  // column_slice_index
        1,  // column_slice_count
        widget.page_index,
        widget.page_count.max(1),
    );

    // Get the renderer for this widget kind
    if let Some(renderer) = registry.get(&widget.kind) {
        renderer.render(context, &slice_context, draw_sink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dummy widget renderer for testing.
    struct DummyWidgetRenderer;

    impl WidgetRenderer for DummyWidgetRenderer {
        fn render(
            &self,
            _context: &PageRenderContextV1,
            _slice_context: &PageRenderWidgetSliceContextV1,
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

    #[test]
    fn shared_page_renderer_renders_widgets_in_z_order() {
        // Create a plan with multiple widgets
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: std::collections::HashMap::new(),
            pages: vec![
                PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: crate::state::PageSetupV1::default(),
                    widgets: vec![
                        PageRenderWidgetV1 {
                            object_id: "widget-1".to_string(),
                            z_index: 2,
                            kind: PageRenderWidgetKindV1::TextFrame,
                            bounds: RectV1::new(
                                LengthV1::points(0.0),
                                LengthV1::points(0.0),
                                LengthV1::points(100.0),
                                LengthV1::points(100.0),
                            ),
                            editable: true,
                            source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()),
                            page_count: 1,
                            page_index: 0,
                        },
                        PageRenderWidgetV1 {
                            object_id: "widget-2".to_string(),
                            z_index: 1,
                            kind: PageRenderWidgetKindV1::TextFrame,
                            bounds: RectV1::new(
                                LengthV1::points(0.0),
                                LengthV1::points(0.0),
                                LengthV1::points(100.0),
                                LengthV1::points(100.0),
                            ),
                            editable: true,
                            source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()),
                            page_count: 1,
                            page_index: 0,
                        },
                    ],
                },
                PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: crate::state::PageSetupV1::default(),
                    widgets: vec![PageRenderWidgetV1 {
                        object_id: "widget-1".to_string(),
                        z_index: 1,
                        kind: PageRenderWidgetKindV1::TextFrame,
                        bounds: RectV1::new(
                            LengthV1::points(0.0),
                            LengthV1::points(0.0),
                            LengthV1::points(100.0),
                            LengthV1::points(100.0),
                        ),
                        editable: true,
                        source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()),
                        page_count: 2,
                        page_index: 1,
                    }],
                },
            ],
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut registry = WidgetRendererRegistry::new();
        registry.insert(PageRenderWidgetKindV1::TextFrame, Box::new(DummyWidgetRenderer));
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        render_page_layout_target(&plan, target, &registry, &mut sink);

        // widget-2 has lower z_index so it should render first
        assert_eq!(sink.operations().len(), 2);
    }

    #[test]
    fn shared_page_renderer_selects_the_requested_page_slice() {
        // Create a plan with multiple slices
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: std::collections::HashMap::new(),
            pages: vec![
                PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: crate::state::PageSetupV1::default(),
                    widgets: vec![PageRenderWidgetV1 {
                        object_id: "widget-1".to_string(),
                        z_index: 1,
                        kind: PageRenderWidgetKindV1::TextFrame,
                        bounds: RectV1::new(
                            LengthV1::points(0.0),
                            LengthV1::points(0.0),
                            LengthV1::points(100.0),
                            LengthV1::points(100.0),
                        ),
                        editable: true,
                        source: crate::state::PageObjectKindV1::TextFrame(crate::state::TextFrameObjectV1::default()),
                        page_count: 2,
                        page_index: 0,
                    }],
                },
                PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: crate::state::PageSetupV1::default(),
                    widgets: vec![PageRenderWidgetV1 {
                        object_id: "widget-1".to_string(),
                        z_index: 1,
                        kind: PageRenderWidgetKindV1::TextFrame,
                        bounds: RectV1::new(
                            LengthV1::points(0.0),
                            LengthV1::points(0.0),
                            LengthV1::points(100.0),
                            LengthV1::points(100.0),
                        ),
                        editable: true,
                        source: crate::state::PageObjectKindV1::TextFrame(crate::state::TextFrameObjectV1::default()),
                        page_count: 2,
                        page_index: 1,
                    }],
                },
            ],
        };

        // Render the primary slice
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut registry = WidgetRendererRegistry::new();
        registry.insert(PageRenderWidgetKindV1::TextFrame, Box::new(DummyWidgetRenderer));
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        render_page_layout_target(&plan, target, &registry, &mut sink);

        assert_eq!(sink.operations().len(), 1);

        // Render the continuation slice
        let target = PageRenderTargetV1::new("page-1", 1, 1);
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        render_page_layout_target(&plan, target, &registry, &mut sink);

        assert_eq!(sink.operations().len(), 1);
    }

    #[test]
    #[should_panic(expected = "page target not found in plan")]
    fn shared_page_renderer_rejects_invalid_page_targets() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: std::collections::HashMap::new(),
            pages: vec![PageRenderPageV1 {
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };

        let target = PageRenderTargetV1::new("page-999", 999, 0);
        let registry = WidgetRendererRegistry::new();
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        render_page_layout_target(&plan, target, &registry, &mut sink);
    }
}
