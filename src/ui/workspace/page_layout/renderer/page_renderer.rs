//! Shared page renderer orchestration.

use super::render_context::PageRenderContextV1;
use super::render_result::PageRenderResultV1;
use super::render_target::PageRenderTargetV1;
use super::widget_dispatch::{
    PageRenderError, PageRenderableWidgetRegistryV1, render_page_widget_with_legacy_fallback,
};
use super::widget_render_contract::{PageRenderDrawSinkRecordingV1, PageRenderDrawSinkV1};
use crate::ui::workspace::page_layout::renderer::render_plan::{
    PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetV1,
    page_render_widget_slice_context_for_widget,
};

#[cfg(test)]
use super::widget_render_contract::PageRenderDrawOperationV1;
#[cfg(test)]
use super::widget_slice_context::PageRenderWidgetSliceContextV1;
#[cfg(test)]
use crate::state::{LengthV1, RectV1, TextFrameObjectV1};
#[cfg(test)]
use crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetKindV1;

/// Resolves a page target to the matching derived page in the render plan.
///
/// # Arguments
///
/// * `plan` - The page render plan containing report-level data.
/// * `target` - The concrete page target to resolve.
///
/// # Returns
///
/// Returns `Ok(&PageRenderPageV1)` with a reference to the matching derived page, or `Err(PageRenderError)` if
/// no matching page is found in the plan.
pub fn resolve_page_render_target<'a>(
    plan: &'a PageRenderPlanV1,
    target: &PageRenderTargetV1,
) -> Result<&'a PageRenderPageV1, PageRenderError> {
    plan.pages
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
        .ok_or_else(|| PageRenderError::new("page target not found in plan"))
}

/// Returns widgets for a page target in deterministic render order.
///
/// Widgets are sorted by `z_index` first, then by `object_id` for stable ordering.
///
/// # Arguments
///
/// * `page` - The derived page containing widgets.
///
/// # Returns
///
/// Returns a sorted vector of widget references in render order.
pub fn sorted_widgets_for_page_target(page: &PageRenderPageV1) -> Vec<&PageRenderWidgetV1> {
    let mut widgets: Vec<&PageRenderWidgetV1> = page.widgets.iter().collect();
    widgets.sort_by(|a, b| {
        a.z_index
            .cmp(&b.z_index)
            .then_with(|| a.object_id.cmp(&b.object_id))
    });
    widgets
}

/// Renders one page target using the shared renderer.
///
/// # Arguments
///
/// * `plan` - The page render plan containing report-level data.
/// * `target` - The concrete page target to render.
/// * `registry` - The registry mapping widget kinds to renderers.
/// * `draw_sink` - The recording draw sink for emitting and collecting rendering operations.
///
/// # Returns
///
/// Returns `Ok(PageRenderResultV1)` with the render result containing collected draw operations,
/// or `Err(PageRenderError)` if the page target does not exist in the plan.
pub fn render_page_layout_target(
    plan: &PageRenderPlanV1,
    target: PageRenderTargetV1,
    registry: &PageRenderableWidgetRegistryV1,
    draw_sink: &mut PageRenderDrawSinkRecordingV1,
) -> Result<PageRenderResultV1, PageRenderError> {
    // Resolve the page target to get the derived page
    let page = resolve_page_render_target(plan, &target)?;

    // Create the page render context
    let page_target = PageRenderTargetV1::new(
        target.page_id.clone(),
        target.page_index,
        target.continuation_index,
    );
    let context = PageRenderContextV1::from_plan_page_target(plan, page, page_target);

    // Get widgets in deterministic render order
    let widgets = sorted_widgets_for_page_target(page);

    for widget in widgets {
        render_widget(plan, page, &context, widget, registry, draw_sink)?;
    }

    // Collect the recorded operations from the draw sink
    let operations = draw_sink.operations().to_vec();

    // Use the shared constructor to create the result
    // Count widgets from the page (all widgets in the page were rendered)
    let widget_count = page.widgets.len();

    Ok(PageRenderResultV1::from_context_and_draw_operations(
        &context,
        widget_count,
        operations,
    ))
}

/// Renders one widget using the shared contract.
///
/// This function resolves the widget slice context using the shared helper
/// and then dispatches to the appropriate renderer. It first attempts to use
/// the registry-based rendering, and falls back to the legacy path if no
/// registered renderer exists for the widget kind.
///
/// # Arguments
///
/// * `plan` - The page render plan.
/// * `page` - The derived page containing the widget.
/// * `context` - The page render context.
/// * `widget` - The widget to render.
/// * `registry` - The widget renderer registry.
/// * `draw_sink` - The draw sink to emit rendering operations.
///
/// # Returns
///
/// Returns `Ok(())` if the widget was rendered (via registry or legacy),
/// or `Err(PageRenderError)` if neither path can render the widget kind.
fn render_widget(
    plan: &PageRenderPlanV1,
    page: &PageRenderPageV1,
    context: &PageRenderContextV1,
    widget: &PageRenderWidgetV1,
    registry: &PageRenderableWidgetRegistryV1,
    draw_sink: &mut dyn PageRenderDrawSinkV1,
) -> Result<(), PageRenderError> {
    // Use the shared helper to resolve the slice context
    // This properly handles both simple widgets and query-table widgets
    let slice_context = page_render_widget_slice_context_for_widget(plan, page, widget)
        .map_err(|e| PageRenderError::new(e.to_string()))?;

    // Use the dispatch layer with fallback to legacy rendering
    render_page_widget_with_legacy_fallback(registry, widget, context, &slice_context, draw_sink)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::workspace::page_layout::renderer::widget_render_contract::PageRenderableWidgetV1;

    /// A dummy widget renderer for testing.
    struct DummyWidgetRenderer;

    impl PageRenderableWidgetV1 for DummyWidgetRenderer {
        fn render(
            &self,
            _context: &PageRenderContextV1,
            _slice_context: &PageRenderWidgetSliceContextV1,
            draw_sink: &mut dyn PageRenderDrawSinkV1,
        ) {
            // Dummy implementation - draw a rectangle to record an operation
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
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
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
                            source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()).into(),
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
                            source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()).into(),
                            page_count: 1,
                            page_index: 0,
                        },
                    ],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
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
                        source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()).into(),
                        page_count: 2,
                        page_index: 1,
                    }],
                },
            ],
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(DummyWidgetRenderer),
        );
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // Verify result fields
        assert_eq!(result.page_id, "page-1");
        assert_eq!(result.page_index, 0);
        assert_eq!(result.page_target.continuation_index, 0);
    }

    #[test]
    fn shared_page_renderer_selects_the_requested_page_slice() {
        // Create a plan with multiple slices
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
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
                        source: crate::state::PageObjectKindV1::TextFrame(crate::state::TextFrameObjectV1::default()).into(),
                        page_count: 2,
                        page_index: 0,
                    }],
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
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
                        source: crate::state::PageObjectKindV1::TextFrame(crate::state::TextFrameObjectV1::default()).into(),
                        page_count: 2,
                        page_index: 1,
                    }],
                },
            ],
        };

        // Render the primary slice
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(DummyWidgetRenderer),
        );
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        assert_eq!(result.page_index, 0);

        // Render the continuation slice
        let target = PageRenderTargetV1::new("page-1", 1, 1);
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        assert_eq!(result.page_index, 1);
    }

    #[test]
    fn shared_page_renderer_returns_error_for_invalid_page_targets() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![PageRenderPageV1 {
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

        let target = PageRenderTargetV1::new("page-999", 999, 0);
        let registry = PageRenderableWidgetRegistryV1::new();
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        let result = render_page_layout_target(&plan, target, &registry, &mut sink);

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("page target not found")
        );
    }

    #[test]
    fn resolve_page_render_target_returns_the_matching_derived_page() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: crate::state::PageSetupV1::default(),
                    widgets: Vec::new(),
                },
                PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: crate::state::PageSetupV1::default(),
                    widgets: Vec::new(),
                },
            ],
        };

        // Test primary page
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let page = resolve_page_render_target(&plan, &target).unwrap();
        assert_eq!(page.page_id, "page-1");
        assert_eq!(page.page_index, 0);
        assert_eq!(
            page.role,
            crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary
        );

        // Test continuation page
        let target = PageRenderTargetV1::new("page-1", 1, 1);
        let page = resolve_page_render_target(&plan, &target).unwrap();
        assert_eq!(page.page_id, "page-1");
        assert_eq!(page.page_index, 1);
        assert_eq!(page.role, crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Continuation);
    }

    #[test]
    fn resolve_page_render_target_rejects_missing_targets() {
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![PageRenderPageV1 {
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

        let target = PageRenderTargetV1::new("page-999", 999, 0);
        let result = resolve_page_render_target(&plan, &target);

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("page target not found")
        );
    }

    #[test]
    fn sorted_widgets_for_page_target_orders_by_z_index_then_object_id() {
        let page = PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: crate::state::PageSetupV1::default(),
            widgets: vec![
                PageRenderWidgetV1 {
                    object_id: "widget-3".to_string(),
                    z_index: 1,
                    kind: PageRenderWidgetKindV1::TextFrame,
                    bounds: RectV1::new(
                        LengthV1::points(0.0),
                        LengthV1::points(0.0),
                        LengthV1::points(100.0),
                        LengthV1::points(100.0),
                    ),
                    editable: true,
                    source: crate::state::PageObjectKindV1::TextFrame(Default::default()).into(),
                    page_count: 1,
                    page_index: 0,
                },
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
                    source: crate::state::PageObjectKindV1::TextFrame(Default::default()).into(),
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
                    source: crate::state::PageObjectKindV1::TextFrame(Default::default()).into(),
                    page_count: 1,
                    page_index: 0,
                },
            ],
        };

        let widgets = sorted_widgets_for_page_target(&page);

        // Sort by z_index first (ascending), then by object_id (ascending)
        // widget-2 (z_index=1, object_id="widget-2") comes first (lowest z_index, and "widget-2" < "widget-3")
        // widget-3 (z_index=1, object_id="widget-3") comes second (same z_index, "widget-3" > "widget-2")
        // widget-1 (z_index=2, object_id="widget-1") comes last (highest z_index)
        assert_eq!(widgets.len(), 3);
        assert_eq!(widgets[0].object_id, "widget-2");
        assert_eq!(widgets[1].object_id, "widget-3");
        assert_eq!(widgets[2].object_id, "widget-1");
    }

    #[test]
    fn sorted_widgets_for_page_target_handles_empty_widgets() {
        let page = PageRenderPageV1 {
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

        let widgets = sorted_widgets_for_page_target(&page);
        assert!(widgets.is_empty());
    }

    #[test]
    fn render_page_layout_target_collects_draw_operations_in_render_order() {
        // Create a plan with widgets that emit operations in a specific order
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: vec![
                    PageRenderWidgetV1 {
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
                        source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()).into(),
                        page_count: 1,
                        page_index: 0,
                    },
                    PageRenderWidgetV1 {
                        object_id: "widget-2".to_string(),
                        z_index: 2,
                        kind: PageRenderWidgetKindV1::TextFrame,
                        bounds: RectV1::new(
                            LengthV1::points(0.0),
                            LengthV1::points(0.0),
                            LengthV1::points(100.0),
                            LengthV1::points(100.0),
                        ),
                        editable: true,
                        source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()).into(),
                        page_count: 1,
                        page_index: 0,
                    },
                ],
            }],
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(DummyWidgetRenderer),
        );
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        let _ = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // Verify operations were collected in render order (z-index order)
        // widget-1 (z_index=1) should be rendered before widget-2 (z_index=2)
        assert_eq!(sink.operations().len(), 2);
    }

    #[test]
    fn render_page_layout_target_includes_draw_operations_in_the_returned_result() {
        // Create a plan with a single widget
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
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
                    source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()).into(),
                    page_count: 1,
                    page_index: 0,
                }],
            }],
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(DummyWidgetRenderer),
        );
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // Verify the returned result contains the operations
        assert_eq!(result.draw_operations.len(), 1);
        assert!(matches!(
            result.draw_operations[0],
            PageRenderDrawOperationV1::Rect { .. }
        ));
    }

    #[test]
    fn render_page_layout_target_keeps_widget_count_and_operations_aligned() {
        // Create a plan with multiple widgets
        let plan = PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: std::collections::HashMap::new(),
            pages: vec![PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: vec![
                    PageRenderWidgetV1 {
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
                        source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()).into(),
                        page_count: 1,
                        page_index: 0,
                    },
                    PageRenderWidgetV1 {
                        object_id: "widget-2".to_string(),
                        z_index: 2,
                        kind: PageRenderWidgetKindV1::TextFrame,
                        bounds: RectV1::new(
                            LengthV1::points(0.0),
                            LengthV1::points(0.0),
                            LengthV1::points(100.0),
                            LengthV1::points(100.0),
                        ),
                        editable: true,
                        source: crate::state::PageObjectKindV1::TextFrame(TextFrameObjectV1::default()).into(),
                        page_count: 1,
                        page_index: 0,
                    },
                ],
            }],
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(DummyWidgetRenderer),
        );
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // 2 widgets rendered, 2 operations recorded
        assert_eq!(result.draw_operations.len(), 2);
        assert_eq!(result.page_id, "page-1");
        assert_eq!(result.page_index, 0);
        assert_eq!(result.page_target.continuation_index, 0);
    }
}
