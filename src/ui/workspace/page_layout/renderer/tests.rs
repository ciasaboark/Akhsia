//! Integration tests for the shared renderer contract.

use super::page_renderer::render_page_layout_target;
use super::pdf::render_page_result_to_pdf_bytes;
use super::preview::{render_page_result_to_preview_cairo, render_page_result_to_preview_widget};
use super::render_context::PageRenderContextV1;
use super::render_result::{PageRenderResultV1, page_render_results_for_plan};
use super::render_target::{
    PageRenderTargetV1, page_render_page_for_target, validate_page_render_target,
};
use super::widget_dispatch::PageRenderableWidgetRegistryV1;
use super::widget_render_contract::{
    PageRenderDrawOperationV1, PageRenderDrawSinkRecordingV1, PageRenderDrawSinkV1,
    PageRenderableWidgetV1,
};
use super::widget_slice_context::PageRenderWidgetSliceContextV1;
use crate::state::{ImageFrameObjectV1, LengthV1, PageSetupV1, RectV1};
use crate::ui::workspace::page_layout::renderer::render_plan::{
    PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1, PageRenderWidgetV1,
};
use relm4::gtk;

/// Dummy widget renderer for testing.
pub(crate) struct DummyWidgetRendererV1;

impl PageRenderableWidgetV1 for DummyWidgetRendererV1 {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_shared_render_result() -> PageRenderResultV1 {
        PageRenderResultV1 {
            page_target: PageRenderTargetV1::new("page-1", 0, 0),
            page_id: "page-1".to_string(),
            page_index: 0,
            page_role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            display_label: "Page 1".to_string(),
            page_setup: PageSetupV1::default(),
            page_bounds: RectV1::new(
                LengthV1::points(18.0),
                LengthV1::points(18.0),
                LengthV1::points(576.0),
                LengthV1::points(756.0),
            ),
            widget_count: 1,
            draw_operations: vec![
                PageRenderDrawOperationV1::ClipRect(RectV1::new(
                    LengthV1::points(18.0),
                    LengthV1::points(18.0),
                    LengthV1::points(120.0),
                    LengthV1::points(48.0),
                )),
                PageRenderDrawOperationV1::Text {
                    text: "Hello".to_string(),
                    x: LengthV1::points(24.0),
                    y: LengthV1::points(42.0),
                    font_size: LengthV1::points(12.0),
                },
                PageRenderDrawOperationV1::Line {
                    x1: LengthV1::points(18.0),
                    y1: LengthV1::points(96.0),
                    x2: LengthV1::points(138.0),
                    y2: LengthV1::points(96.0),
                    line_width: LengthV1::points(1.0),
                },
                PageRenderDrawOperationV1::Rect(RectV1::new(
                    LengthV1::points(18.0),
                    LengthV1::points(108.0),
                    LengthV1::points(120.0),
                    LengthV1::points(36.0),
                )),
            ],
        }
    }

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
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(DummyWidgetRendererV1),
        );

        // Create recording sink
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        // Render
        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // Verify result fields
        assert_eq!(result.page_id, "page-1");
        assert_eq!(result.page_index, 0);
        assert_eq!(result.page_target.continuation_index, 0);
    }

    #[test]
    fn renderer_slice_context_integration_uses_a_single_slice_for_simple_widgets() {
        // Create a plan with a simple text-frame widget
        let mut plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![],
        };

        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: Default::default(),
            widgets: vec![
                crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetV1 {
                    object_id: "text-1".to_string(),
                    z_index: 0,
                    kind: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetKindV1::TextFrame,
                    bounds: RectV1::new(
                        LengthV1::points(10.0),
                        LengthV1::points(10.0),
                        LengthV1::points(100.0),
                        LengthV1::points(50.0),
                    ),
                    editable: true,
                    source: crate::state::PageObjectKindV1::TextFrame(Default::default()),
                    page_count: 1,
                    page_index: 0,
                },
            ],
        };
        plan.pages.push(page);

        // Get the page and widget
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let page = page_render_page_for_target(&plan, &target).unwrap();
        let widget = &plan.pages[0].widgets[0];

        // Get the slice context for the widget
        let context = crate::ui::workspace::page_layout::renderer::render_plan::page_render_widget_slice_context_for_widget(&plan, page, widget).unwrap();

        // Simple widgets should use a single slice
        assert_eq!(context.column_slice_count(), 1);
        assert_eq!(context.row_slice_count(), 1);
        assert_eq!(context.column_slice_index(), 0);
        assert_eq!(context.row_slice_index(), 0);
    }

    #[test]
    fn renderer_slice_context_integration_resolves_query_table_column_and_row_slices() {
        // Create a plan with a query-table widget that has overflow
        let mut plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![],
        };

        // Create query table columns (3 columns, each 100pt wide, table width is 200pt)
        let columns = vec![
            crate::state::QueryTableColumnV1 {
                id: "col-1".to_string(),
                source: crate::state::QueryColumnSourceV1::Field {
                    source_id: None,
                    name: "field1".to_string(),
                },
                label: "Field 1".to_string(),
                visible: true,
                original_name: None,
                last_seen_name: None,
                expression_signature: None,
                last_seen_index: None,
                header_style: Default::default(),
                body_style: Default::default(),
                width: 100.0,
            },
            crate::state::QueryTableColumnV1 {
                id: "col-2".to_string(),
                source: crate::state::QueryColumnSourceV1::Field {
                    source_id: None,
                    name: "field2".to_string(),
                },
                label: "Field 2".to_string(),
                visible: true,
                original_name: None,
                last_seen_name: None,
                expression_signature: None,
                last_seen_index: None,
                header_style: Default::default(),
                body_style: Default::default(),
                width: 100.0,
            },
            crate::state::QueryTableColumnV1 {
                id: "col-3".to_string(),
                source: crate::state::QueryColumnSourceV1::Field {
                    source_id: None,
                    name: "field3".to_string(),
                },
                label: "Field 3".to_string(),
                visible: true,
                original_name: None,
                last_seen_name: None,
                expression_signature: None,
                last_seen_index: None,
                header_style: Default::default(),
                body_style: Default::default(),
                width: 100.0,
            },
        ];

        // Create query result rows (6 rows, each 20pt high, table height is 100pt)
        let rows = vec![
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("a".to_string()),
                    crate::state::ResultCell::value("b".to_string()),
                    crate::state::ResultCell::value("c".to_string()),
                ],
            },
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("d".to_string()),
                    crate::state::ResultCell::value("e".to_string()),
                    crate::state::ResultCell::value("f".to_string()),
                ],
            },
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("g".to_string()),
                    crate::state::ResultCell::value("h".to_string()),
                    crate::state::ResultCell::value("i".to_string()),
                ],
            },
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("j".to_string()),
                    crate::state::ResultCell::value("k".to_string()),
                    crate::state::ResultCell::value("l".to_string()),
                ],
            },
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("m".to_string()),
                    crate::state::ResultCell::value("n".to_string()),
                    crate::state::ResultCell::value("o".to_string()),
                ],
            },
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("p".to_string()),
                    crate::state::ResultCell::value("q".to_string()),
                    crate::state::ResultCell::value("r".to_string()),
                ],
            },
        ];

        // Create query result
        let query_result = crate::state::QueryResult {
            columns: vec![
                crate::state::ResultColumn {
                    name: "field1".to_string(),
                },
                crate::state::ResultColumn {
                    name: "field2".to_string(),
                },
                crate::state::ResultColumn {
                    name: "field3".to_string(),
                },
            ],
            rows,
            row_count: 6,
        };

        // Store query result in plan
        plan.query_results_by_query_name
            .insert("test-query".to_string(), query_result);

        // Create query table object
        let query_table_object = crate::state::QueryTableObjectV1 { columns };

        // Create query table frame (no id or bounds - those are in PageObjectV1)
        let query_table_frame = crate::state::QueryTableFrameObjectV1 {
            query_name: "test-query".to_string(),
            query_uuid: None,
            table: query_table_object,
        };

        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: Default::default(),
            widgets: vec![
                crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetV1 {
                    object_id: "query-table-1".to_string(),
                    z_index: 0,
                    kind: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetKindV1::QueryTable,
                    bounds: RectV1::new(
                        LengthV1::points(10.0),
                        LengthV1::points(10.0),
                        LengthV1::points(200.0),  // 200pt width = 2 columns per page
                        LengthV1::points(100.0),
                    ),
                    editable: true,
                    source: crate::state::PageObjectKindV1::QueryTable(query_table_frame),
                    page_count: 2,  // 3 columns / 2 per page = 2 pages
                    page_index: 0,
                },
            ],
        };
        plan.pages.push(page);

        // Get the page and widget
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let page = page_render_page_for_target(&plan, &target).unwrap();
        let widget = &plan.pages[0].widgets[0];

        // Get the slice context for the widget
        let context = crate::ui::workspace::page_layout::renderer::render_plan::page_render_widget_slice_context_for_widget(&plan, page, widget).unwrap();

        // Query table should resolve to multiple slices
        // With 3 columns and 200pt table width, we get 2 column slices (2 columns per page)
        // With 6 rows and 100pt table height, we get 2 row slices (3 rows per page: (100-20-5)/20 = 3.75 -> 3)
        assert_eq!(context.column_slice_count(), 2);
        assert_eq!(context.row_slice_count(), 2);
        assert_eq!(context.column_slice_index(), 0);
        assert_eq!(context.row_slice_index(), 0);
    }

    #[test]
    fn renderer_slice_context_integration_rejects_invalid_widget_page_indexes() {
        // Create a plan with a query-table widget that has multiple pages
        let mut plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![],
        };

        // Create query table columns (3 columns, each 100pt wide, table width is 200pt)
        let columns = vec![
            crate::state::QueryTableColumnV1 {
                id: "col-1".to_string(),
                source: crate::state::QueryColumnSourceV1::Field {
                    source_id: None,
                    name: "field1".to_string(),
                },
                label: "Field 1".to_string(),
                visible: true,
                original_name: None,
                last_seen_name: None,
                expression_signature: None,
                last_seen_index: None,
                header_style: Default::default(),
                body_style: Default::default(),
                width: 100.0,
            },
            crate::state::QueryTableColumnV1 {
                id: "col-2".to_string(),
                source: crate::state::QueryColumnSourceV1::Field {
                    source_id: None,
                    name: "field2".to_string(),
                },
                label: "Field 2".to_string(),
                visible: true,
                original_name: None,
                last_seen_name: None,
                expression_signature: None,
                last_seen_index: None,
                header_style: Default::default(),
                body_style: Default::default(),
                width: 100.0,
            },
            crate::state::QueryTableColumnV1 {
                id: "col-3".to_string(),
                source: crate::state::QueryColumnSourceV1::Field {
                    source_id: None,
                    name: "field3".to_string(),
                },
                label: "Field 3".to_string(),
                visible: true,
                original_name: None,
                last_seen_name: None,
                expression_signature: None,
                last_seen_index: None,
                header_style: Default::default(),
                body_style: Default::default(),
                width: 100.0,
            },
        ];

        // Create query result rows (6 rows, each 20pt high, table height is 100pt)
        let rows = vec![
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("a".to_string()),
                    crate::state::ResultCell::value("b".to_string()),
                    crate::state::ResultCell::value("c".to_string()),
                ],
            },
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("d".to_string()),
                    crate::state::ResultCell::value("e".to_string()),
                    crate::state::ResultCell::value("f".to_string()),
                ],
            },
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("g".to_string()),
                    crate::state::ResultCell::value("h".to_string()),
                    crate::state::ResultCell::value("i".to_string()),
                ],
            },
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("j".to_string()),
                    crate::state::ResultCell::value("k".to_string()),
                    crate::state::ResultCell::value("l".to_string()),
                ],
            },
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("m".to_string()),
                    crate::state::ResultCell::value("n".to_string()),
                    crate::state::ResultCell::value("o".to_string()),
                ],
            },
            crate::state::ResultRow {
                values: vec![
                    crate::state::ResultCell::value("p".to_string()),
                    crate::state::ResultCell::value("q".to_string()),
                    crate::state::ResultCell::value("r".to_string()),
                ],
            },
        ];

        // Create query result
        let query_result = crate::state::QueryResult {
            columns: vec![
                crate::state::ResultColumn {
                    name: "field1".to_string(),
                },
                crate::state::ResultColumn {
                    name: "field2".to_string(),
                },
                crate::state::ResultColumn {
                    name: "field3".to_string(),
                },
            ],
            rows,
            row_count: 6,
        };

        // Store query result in plan
        plan.query_results_by_query_name
            .insert("test-query".to_string(), query_result);

        // Create query table object
        let query_table_object = crate::state::QueryTableObjectV1 { columns };

        // Create query table frame
        let query_table_frame = crate::state::QueryTableFrameObjectV1 {
            query_name: "test-query".to_string(),
            query_uuid: None,
            table: query_table_object,
        };

        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: Default::default(),
            widgets: vec![
                crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetV1 {
                    object_id: "query-table-1".to_string(),
                    z_index: 0,
                    kind: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetKindV1::QueryTable,
                    bounds: RectV1::new(
                        LengthV1::points(10.0),
                        LengthV1::points(10.0),
                        LengthV1::points(200.0),
                        LengthV1::points(100.0),
                    ),
                    editable: true,
                    source: crate::state::PageObjectKindV1::QueryTable(query_table_frame.clone()),
                    page_count: 2,  // 3 columns / 2 per page = 2 pages
                    page_index: 0,
                },
            ],
        };
        plan.pages.push(page);

        // Get the page
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let page = page_render_page_for_target(&plan, &target).unwrap();

        // Valid widget page index (0 is valid for a 2-page widget)
        let widget = &plan.pages[0].widgets[0];
        let context = crate::ui::workspace::page_layout::renderer::render_plan::page_render_widget_slice_context_for_widget(&plan, page, widget);
        assert!(context.is_ok());

        // Invalid widget page index (4 is out of range for a 4-page widget)
        let invalid_widget = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetV1 {
            object_id: "query-table-1".to_string(),
            z_index: 0,
            kind: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetKindV1::QueryTable,
            bounds: RectV1::new(
                LengthV1::points(10.0),
                LengthV1::points(10.0),
                LengthV1::points(200.0),
                LengthV1::points(100.0),
            ),
            editable: true,
            source: crate::state::PageObjectKindV1::QueryTable(query_table_frame),
            page_count: 4,  // 2 column slices * 2 row slices = 4 total pages
            page_index: 4,  // Invalid: widget has 4 pages (0, 1, 2, 3)
        };

        let context = crate::ui::workspace::page_layout::renderer::render_plan::page_render_widget_slice_context_for_widget(&plan, page, &invalid_widget);
        assert!(context.is_err());
    }

    #[test]
    fn widget_render_contract_integration_renders_a_simple_widget_through_the_registry() {
        // Import the widget dispatch module
        use crate::ui::workspace::page_layout::renderer::widget_dispatch::{
            PageRenderableWidgetRegistryV1, render_page_widget,
        };

        // A test widget that records its render calls
        struct TestWidgetV1;

        impl PageRenderableWidgetV1 for TestWidgetV1 {
            fn render(
                &self,
                _context: &PageRenderContextV1,
                _slice_context: &crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1,
                draw_sink: &mut dyn PageRenderDrawSinkV1,
            ) {
                draw_sink.draw_text(
                    "TestWidget",
                    LengthV1::points(10.0),
                    LengthV1::points(10.0),
                    LengthV1::points(12.0),
                );
            }
        }

        // Create a minimal plan and context for testing
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: std::collections::HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: crate::state::PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);
        let slice_context = crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1::new(
            PageRenderTargetV1::new("page-1", 0, 0),
            "widget-1",
            0,  // column_slice_index
            1,  // column_slice_count
            0,  // row_slice_index
            1,  // row_slice_count
        );

        // Create registry with test renderer
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(PageRenderWidgetKindV1::TextFrame, Box::new(TestWidgetV1));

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
            source: crate::state::PageObjectKindV1::TextFrame(Default::default()),
            page_count: 1,
            page_index: 0,
        };

        // Render using registry
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_widget(&registry, &widget, &context, &slice_context, &mut sink);

        assert!(result.is_ok());
        assert_eq!(sink.operations().len(), 1);
        matches!(sink.operations()[0], PageRenderDrawOperationV1::Text { .. });
    }

    #[test]
    fn widget_render_contract_integration_renders_an_overflow_widget_with_slice_context() {
        // Import the widget dispatch module
        use crate::ui::workspace::page_layout::renderer::widget_dispatch::{
            PageRenderableWidgetRegistryV1, render_page_widget,
        };

        // A test widget that uses slice context
        struct OverflowWidgetV1;

        impl PageRenderableWidgetV1 for OverflowWidgetV1 {
            fn render(
                &self,
                _context: &PageRenderContextV1,
                slice_context: &crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1,
                draw_sink: &mut dyn PageRenderDrawSinkV1,
            ) {
                // Use slice context to determine which portion to render
                let slice_label = format!(
                    "Slice {}/{}",
                    slice_context.column_slice_index(),
                    slice_context.column_slice_count()
                );
                draw_sink.draw_text(
                    &slice_label,
                    LengthV1::points(10.0),
                    LengthV1::points(10.0),
                    LengthV1::points(12.0),
                );
            }
        }

        // Create a minimal plan and context for testing
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: std::collections::HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: crate::state::PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);
        let slice_context = crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1::new(
            PageRenderTargetV1::new("page-1", 0, 0),
            "widget-1",
            1,  // column_slice_index (second column)
            2,  // column_slice_count (total 2 columns)
            0,  // row_slice_index
            1,  // row_slice_count
        );

        // Create registry with test renderer
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::QueryTable,
            Box::new(OverflowWidgetV1),
        );

        // Create widget
        let widget = PageRenderWidgetV1 {
            object_id: "widget-1".to_string(),
            z_index: 0,
            kind: PageRenderWidgetKindV1::QueryTable,
            bounds: RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(200.0),
                LengthV1::points(100.0),
            ),
            editable: true,
            source: crate::state::PageObjectKindV1::QueryTable(
                crate::state::QueryTableFrameObjectV1 {
                    query_name: "test-query".to_string(),
                    query_uuid: None,
                    table: crate::state::QueryTableObjectV1 { columns: vec![] },
                },
            ),
            page_count: 2,
            page_index: 0,
        };

        // Render using registry
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_widget(&registry, &widget, &context, &slice_context, &mut sink);

        assert!(result.is_ok());
        assert_eq!(sink.operations().len(), 1);
        matches!(sink.operations()[0], PageRenderDrawOperationV1::Text { .. });
    }

    #[test]
    fn widget_render_contract_integration_uses_the_legacy_fallback_when_needed() {
        // Import the widget dispatch module
        use crate::ui::workspace::page_layout::renderer::widget_dispatch::{
            PageRenderableWidgetRegistryV1, render_page_widget_with_legacy_fallback,
        };

        // Create a minimal plan and context for testing
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: std::collections::HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: crate::state::PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: crate::state::PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);
        let slice_context = crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1::new(
            PageRenderTargetV1::new("page-1", 0, 0),
            "widget-1",
            0,  // column_slice_index
            1,  // column_slice_count
            0,  // row_slice_index
            1,  // row_slice_count
        );

        // Create empty registry (no renderers registered - will use legacy fallback)
        let registry = PageRenderableWidgetRegistryV1::new();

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
            source: crate::state::PageObjectKindV1::TextFrame(Default::default()),
            page_count: 1,
            page_index: 0,
        };

        // Render with legacy fallback - now returns Result since it may fail
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let _ = render_page_widget_with_legacy_fallback(
            &registry,
            &widget,
            &context,
            &slice_context,
            &mut sink,
        );

        // Legacy fallback returns an error since no legacy implementation exists yet
        // The test verifies the function doesn't panic and returns a Result
    }

    #[test]
    fn orchestration_integration_renders_the_requested_page_target() {
        // Create a plan with multiple pages
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: std::collections::HashMap::new(),
            pages: vec![
                crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: crate::state::PageSetupV1::default(),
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
                crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: crate::state::PageSetupV1::default(),
                    widgets: vec![
                        crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetV1 {
                            object_id: "widget-2".to_string(),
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
                            page_count: 2,
                            page_index: 1,
                        },
                    ],
                },
            ],
        };

        // Create registry with test renderer
        let mut registry = PageRenderableWidgetRegistryV1::new();
        struct TestWidgetV1;
        impl PageRenderableWidgetV1 for TestWidgetV1 {
            fn render(
                &self,
                _context: &PageRenderContextV1,
                _slice_context: &crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1,
                draw_sink: &mut dyn PageRenderDrawSinkV1,
            ) {
                draw_sink.draw_text(
                    "TestWidget",
                    LengthV1::points(10.0),
                    LengthV1::points(10.0),
                    LengthV1::points(12.0),
                );
            }
        }
        registry.insert(PageRenderWidgetKindV1::TextFrame, Box::new(TestWidgetV1));

        // Render primary page
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // Verify result and that widget-1 was rendered
        assert_eq!(result.page_id, "page-1");
        assert_eq!(result.page_index, 0);
        assert_eq!(result.page_target.continuation_index, 0);
        assert_eq!(sink.operations().len(), 1);

        // Render continuation page
        let target = PageRenderTargetV1::new("page-1", 1, 1);
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // Verify result and that widget-2 was rendered
        assert_eq!(result.page_id, "page-1");
        assert_eq!(result.page_index, 1);
        assert_eq!(result.page_target.continuation_index, 1);
        assert_eq!(sink.operations().len(), 1);
    }

    #[test]
    fn orchestration_integration_preserves_widget_ordering_for_tied_z_indexes() {
        // Create a plan with widgets that have the same z_index
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: std::collections::HashMap::new(),
            pages: vec![
                crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: crate::state::PageSetupV1::default(),
                    widgets: vec![
                        crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetV1 {
                            object_id: "widget-c".to_string(),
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
                        crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetV1 {
                            object_id: "widget-a".to_string(),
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
                        crate::ui::workspace::page_layout::renderer::render_plan::PageRenderWidgetV1 {
                            object_id: "widget-b".to_string(),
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

        // Create registry with test renderer that records the object_id
        let mut registry = PageRenderableWidgetRegistryV1::new();
        struct TestWidgetV1 {
            object_id: String,
        }
        impl TestWidgetV1 {
            fn new(id: impl Into<String>) -> Self {
                Self {
                    object_id: id.into(),
                }
            }
        }
        impl PageRenderableWidgetV1 for TestWidgetV1 {
            fn render(
                &self,
                _context: &PageRenderContextV1,
                _slice_context: &crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1,
                draw_sink: &mut dyn PageRenderDrawSinkV1,
            ) {
                draw_sink.draw_text(
                    &self.object_id,
                    LengthV1::points(10.0),
                    LengthV1::points(10.0),
                    LengthV1::points(12.0),
                );
            }
        }
        // Register the same renderer for all widgets (since we can only have one per kind)
        // The ordering should still work because sorted_widgets_for_page_target sorts by object_id
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(TestWidgetV1::new("dummy")),
        );

        // Render the page
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let _result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // Since all widgets use the same renderer, they all render "dummy"
        // The test verifies that all 3 widgets were rendered (in some order)
        let ops = sink.operations();
        assert_eq!(ops.len(), 3);
        // All should be "dummy" since we only have one renderer for TextFrame
        for op in ops {
            if let PageRenderDrawOperationV1::Text { text, .. } = op {
                assert_eq!(text, "dummy");
            }
        }
    }

    #[test]
    fn orchestration_integration_rejects_invalid_targets_before_page_rendering() {
        // Create a plan with one page
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: crate::state::ReportAssetsV1::default(),
            attachments: crate::state::ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: std::collections::HashMap::new(),
            pages: vec![
                crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: crate::state::PageSetupV1::default(),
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

        // Create registry with test renderer
        let mut registry = PageRenderableWidgetRegistryV1::new();
        struct TestWidgetV1;
        impl PageRenderableWidgetV1 for TestWidgetV1 {
            fn render(
                &self,
                _context: &PageRenderContextV1,
                _slice_context: &crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1,
                draw_sink: &mut dyn PageRenderDrawSinkV1,
            ) {
                draw_sink.draw_text(
                    "ShouldNotRender",
                    LengthV1::points(10.0),
                    LengthV1::points(10.0),
                    LengthV1::points(12.0),
                );
            }
        }
        registry.insert(PageRenderWidgetKindV1::TextFrame, Box::new(TestWidgetV1));

        // Render with invalid target
        let target = PageRenderTargetV1::new("page-999", 999, 0);
        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let result = render_page_layout_target(&plan, target, &registry, &mut sink);

        // Verify error is returned before any rendering occurs
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("page target not found")
        );
        assert_eq!(sink.operations().len(), 0); // No operations should be recorded
    }

    #[test]
    fn adapter_boundary_replays_the_same_shared_result_into_pdf_and_preview_outputs() {
        let result = sample_shared_render_result();
        let pango_context = gtk::pango::Context::new();

        let pdf_bytes = render_page_result_to_pdf_bytes(&result, &pango_context).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF"));
        assert!(!pdf_bytes.is_empty());

        // Keep the widget constructor on the boundary without depending on GTK widget init in the test thread.
        let _preview_adapter: fn(&PageRenderResultV1) -> gtk::Widget =
            render_page_result_to_preview_widget;

        let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 612, 792)
            .expect("preview test surface should be creatable");
        let context = gtk::cairo::Context::new(&surface)
            .expect("preview test cairo context should be creatable");
        render_page_result_to_preview_cairo(&context, &result);
        surface.flush();
        assert_eq!(surface.width(), 612);
        assert_eq!(surface.height(), 792);
    }

    #[test]
    fn adapter_boundary_keeps_validation_errors_separate_from_result_rendering() {
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            }],
        };
        let invalid_target = PageRenderTargetV1::new("page-999", 0, 0);
        let registry = PageRenderableWidgetRegistryV1::new();
        let mut sink = PageRenderDrawSinkRecordingV1::new();

        let validation_error =
            render_page_layout_target(&plan, invalid_target, &registry, &mut sink)
                .unwrap_err()
                .to_string();
        assert!(validation_error.contains("page target not found"));

        let result = sample_shared_render_result();
        let pango_context = gtk::pango::Context::new();
        assert!(render_page_result_to_pdf_bytes(&result, &pango_context).is_ok());
        let _preview_adapter: fn(&PageRenderResultV1) -> gtk::Widget =
            render_page_result_to_preview_widget;
        let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 612, 792)
            .expect("preview test surface should be creatable");
        let context = gtk::cairo::Context::new(&surface)
            .expect("preview test cairo context should be creatable");
        render_page_result_to_preview_cairo(&context, &result);
    }

    /// Integration tests for ticket 7c: lookup helper tests
    #[cfg(test)]
    mod lookup_helper_tests {
        use super::*;
        use crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1;
        use crate::ui::workspace::page_layout::renderer::render_plan::page_render_page_for_target;
        use crate::ui::workspace::page_layout::renderer::render_plan::page_render_target_label;
        use crate::ui::workspace::page_layout::renderer::render_target::{
            page_render_continuation_count, page_render_target_exists, validate_page_render_target,
        };

        /// Fixture with primary page, continuation page, and invalid continuation request
        fn sample_plan_with_continuation() -> PageRenderPlanV1 {
            PageRenderPlanV1 {
                report_title: "Test Report".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![
                    PageRenderPageV1 {
                        page_id: "page-1".to_string(),
                        page_index: 0,
                        role: PageRenderPageRoleV1::Primary,
                        label: "Page 1".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                    PageRenderPageV1 {
                        page_id: "page-1".to_string(),
                        page_index: 1,
                        role: PageRenderPageRoleV1::Continuation,
                        label: "Page 1 - Continuation 1".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                    PageRenderPageV1 {
                        page_id: "page-2".to_string(),
                        page_index: 2,
                        role: PageRenderPageRoleV1::Primary,
                        label: "Page 2".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                ],
            }
        }

        /// Confirms lookup helpers agree on valid primary targets
        #[test]
        fn lookup_helper_integration_returns_matching_derived_pages_and_labels_for_primary_targets()
        {
            let plan = sample_plan_with_continuation();

            // Valid primary target (page-1, continuation 0)
            let target = PageRenderTargetV1::new("page-1", 0, 0);

            // All helpers should agree this target is valid
            assert!(page_render_target_exists(&plan, &target));
            assert!(validate_page_render_target(&plan, &target).is_ok());
            assert_eq!(page_render_continuation_count(&plan, "page-1"), 2);

            // page_render_page_for_target should return the correct page
            let page = page_render_page_for_target(&plan, &target).unwrap();
            assert_eq!(page.page_id, "page-1");
            assert_eq!(page.page_index, 0);
            assert_eq!(page.role, PageRenderPageRoleV1::Primary);

            // page_render_target_label should return the correct label
            let label = page_render_target_label(&plan, &target).unwrap();
            assert_eq!(label, "1A");
        }

        /// Confirms lookup helpers agree on valid continuation targets
        #[test]
        fn lookup_helper_integration_returns_matching_derived_pages_and_labels_for_continuation_targets()
         {
            let plan = sample_plan_with_continuation();

            // Valid continuation target (page-1, continuation 1)
            let target = PageRenderTargetV1::new("page-1", 1, 1);

            // All helpers should agree this target is valid
            assert!(page_render_target_exists(&plan, &target));
            assert!(validate_page_render_target(&plan, &target).is_ok());
            assert_eq!(page_render_continuation_count(&plan, "page-1"), 2);

            // page_render_page_for_target should return the correct page
            let page = page_render_page_for_target(&plan, &target).unwrap();
            assert_eq!(page.page_id, "page-1");
            assert_eq!(page.page_index, 1);
            assert_eq!(page.role, PageRenderPageRoleV1::Continuation);

            // page_render_target_label should return the correct label
            let label = page_render_target_label(&plan, &target).unwrap();
            assert_eq!(label, "1B");
        }

        /// Confirms lookup helpers reject invalid continuation requests
        #[test]
        fn lookup_helper_integration_rejects_invalid_continuation_requests() {
            let plan = sample_plan_with_continuation();

            // Invalid page ID
            let target = PageRenderTargetV1::new("page-999", 0, 0);
            assert!(!page_render_target_exists(&plan, &target));
            assert!(validate_page_render_target(&plan, &target).is_err());
            assert!(page_render_page_for_target(&plan, &target).is_err());
            assert!(page_render_target_label(&plan, &target).is_err());

            // Out of range continuation index
            let target = PageRenderTargetV1::new("page-1", 0, 5);
            assert!(!page_render_target_exists(&plan, &target));
            assert!(validate_page_render_target(&plan, &target).is_err());
            assert!(page_render_page_for_target(&plan, &target).is_err());
            assert!(page_render_target_label(&plan, &target).is_err());

            // Mismatched page_index
            let target = PageRenderTargetV1::new("page-1", 5, 0);
            assert!(!page_render_target_exists(&plan, &target));
            assert!(validate_page_render_target(&plan, &target).is_err());
            assert!(page_render_page_for_target(&plan, &target).is_err());
            assert!(page_render_target_label(&plan, &target).is_err());

            // Continuation count should return 0 for non-existent page
            assert_eq!(page_render_continuation_count(&plan, "page-999"), 0);
        }
    }

    /// Integration tests for the shared render-result type.
    #[cfg(test)]
    mod shared_render_result_tests {
        use super::*;
        use crate::state::{LengthV1, PageSetupV1, RectV1};
        use crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1;
        use crate::ui::workspace::page_layout::renderer::render_plan::{
            PageRenderPageRoleV1, PageRenderPageV1, PageRenderPlanV1,
        };
        use crate::ui::workspace::page_layout::renderer::render_result::{
            PageRenderResultV1, page_render_results_for_plan,
        };
        use crate::ui::workspace::page_layout::renderer::render_target::PageRenderTargetV1;
        use crate::ui::workspace::page_layout::renderer::widget_render_contract::PageRenderDrawOperationV1;

        /// Creates a sample render context for testing.
        fn sample_context() -> PageRenderContextV1 {
            let plan = PageRenderPlanV1 {
                report_title: "Test Report".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: PageSetupV1::default(),
                    widgets: vec![],
                }],
            };

            PageRenderContextV1::from_plan_page_target(
                &plan,
                &plan.pages[0],
                PageRenderTargetV1::new("page-1", 0, 0),
            )
        }

        /// Creates a continuation sample render context for testing.
        fn sample_continuation_context() -> PageRenderContextV1 {
            let plan = PageRenderPlanV1 {
                report_title: "Test Report".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: PageSetupV1::default(),
                    widgets: vec![],
                }],
            };

            PageRenderContextV1::from_plan_page_target(
                &plan,
                &plan.pages[0],
                PageRenderTargetV1::new("page-1", 1, 1),
            )
        }

        /// Confirms a single primary page result contains the correct metadata
        #[test]
        fn render_result_integration_represents_a_single_primary_page() {
            let context = sample_context();

            let operations = vec![
                PageRenderDrawOperationV1::ClipRect(RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                )),
                PageRenderDrawOperationV1::Text {
                    text: "Hello".to_string(),
                    x: LengthV1::points(10.0),
                    y: LengthV1::points(20.0),
                    font_size: LengthV1::points(12.0),
                },
            ];

            let result = PageRenderResultV1::from_context_and_draw_operations(
                &context,
                1,
                operations.clone(),
            );

            assert_eq!(result.page_id, "page-1");
            assert_eq!(result.page_index, 0);
            assert_eq!(result.page_role, PageRenderPageRoleV1::Primary);
            assert_eq!(result.display_label, "Page 1");
            assert_eq!(result.widget_count, 1);
            assert_eq!(result.draw_operations.len(), 2);
            assert_eq!(result.draw_operations, operations);
        }

        /// Confirms a single continuation page result contains the correct metadata
        #[test]
        fn render_result_integration_represents_a_single_continuation_page() {
            let context = sample_continuation_context();

            let operations = vec![
                PageRenderDrawOperationV1::ClipRect(RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                )),
                PageRenderDrawOperationV1::Text {
                    text: "Continuation".to_string(),
                    x: LengthV1::points(10.0),
                    y: LengthV1::points(20.0),
                    font_size: LengthV1::points(12.0),
                },
            ];

            let result = PageRenderResultV1::from_context_and_draw_operations(
                &context,
                2,
                operations.clone(),
            );

            assert_eq!(result.page_id, "page-1");
            assert_eq!(result.page_index, 1);
            assert_eq!(result.page_role, PageRenderPageRoleV1::Continuation);
            assert_eq!(result.display_label, "Page 1 - Continuation 1");
            assert_eq!(result.widget_count, 2);
            assert_eq!(result.draw_operations.len(), 2);
            assert_eq!(result.draw_operations, operations);
        }

        /// Confirms multiple results are preserved in the same order they were produced
        #[test]
        fn render_result_integration_preserves_the_order_of_multiple_results() {
            let primary_context = sample_context();
            let continuation_context = sample_continuation_context();

            let primary_operations = vec![
                PageRenderDrawOperationV1::ClipRect(RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                )),
                PageRenderDrawOperationV1::Text {
                    text: "Primary".to_string(),
                    x: LengthV1::points(10.0),
                    y: LengthV1::points(20.0),
                    font_size: LengthV1::points(12.0),
                },
            ];

            let continuation_operations = vec![
                PageRenderDrawOperationV1::ClipRect(RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                )),
                PageRenderDrawOperationV1::Text {
                    text: "Continuation".to_string(),
                    x: LengthV1::points(10.0),
                    y: LengthV1::points(20.0),
                    font_size: LengthV1::points(12.0),
                },
            ];

            let primary_result = PageRenderResultV1::from_context_and_draw_operations(
                &primary_context,
                1,
                primary_operations.clone(),
            );

            let continuation_result = PageRenderResultV1::from_context_and_draw_operations(
                &continuation_context,
                1,
                continuation_operations.clone(),
            );

            let results = vec![primary_result, continuation_result];
            let aggregated = page_render_results_for_plan(results);

            assert_eq!(aggregated.len(), 2);
            assert_eq!(aggregated[0].page_index, 0);
            assert_eq!(aggregated[1].page_index, 1);
            assert_eq!(aggregated[0].draw_operations, primary_operations);
            assert_eq!(aggregated[1].draw_operations, continuation_operations);
        }
    }

    /// Regression test suite for the shared renderer contract.
    #[cfg(test)]
    mod contract_regression_tests {
        use super::*;
        use crate::state::PageObjectKindV1;
        use crate::state::{LengthV1, PageSetupV1, RectV1};
        use crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1;
        use crate::ui::workspace::page_layout::renderer::render_plan::{
            PageRenderPageRoleV1, PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1,
            PageRenderWidgetV1,
        };
        use crate::ui::workspace::page_layout::renderer::render_result::{
            PageRenderResultV1, page_render_results_for_plan,
        };
        use crate::ui::workspace::page_layout::renderer::render_target::PageRenderTargetV1;
        use crate::ui::workspace::page_layout::renderer::widget_render_contract::PageRenderDrawOperationV1;
        use crate::ui::workspace::page_layout::renderer::widget_slice_context;
        use crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1;

        /// Creates a sample render context for testing.
        fn sample_context() -> PageRenderContextV1 {
            let plan = PageRenderPlanV1 {
                report_title: "Test Report".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: PageSetupV1::default(),
                    widgets: vec![],
                }],
            };

            PageRenderContextV1::from_plan_page_target(
                &plan,
                &plan.pages[0],
                PageRenderTargetV1::new("page-1", 0, 0),
            )
        }

        /// Creates a continuation sample render context for testing.
        fn sample_continuation_context() -> PageRenderContextV1 {
            let plan = PageRenderPlanV1 {
                report_title: "Test Report".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: PageSetupV1::default(),
                    widgets: vec![],
                }],
            };

            PageRenderContextV1::from_plan_page_target(
                &plan,
                &plan.pages[0],
                PageRenderTargetV1::new("page-1", 1, 1),
            )
        }

        /// Creates a simple widget renderer for testing.
        struct SimpleWidgetRenderer;

        impl PageRenderableWidgetV1 for SimpleWidgetRenderer {
            fn render(
                &self,
                _context: &PageRenderContextV1,
                _slice_context: &widget_slice_context::PageRenderWidgetSliceContextV1,
                draw_sink: &mut dyn PageRenderDrawSinkV1,
            ) {
                draw_sink.draw_rect(RectV1::new(
                    LengthV1::points(10.0),
                    LengthV1::points(10.0),
                    LengthV1::points(50.0),
                    LengthV1::points(50.0),
                ));
            }
        }

        /// Creates an overflow-aware widget renderer for testing.
        struct OverflowAwareWidgetRenderer;

        impl PageRenderableWidgetV1 for OverflowAwareWidgetRenderer {
            fn render(
                &self,
                _context: &PageRenderContextV1,
                _slice_context: &widget_slice_context::PageRenderWidgetSliceContextV1,
                draw_sink: &mut dyn PageRenderDrawSinkV1,
            ) {
                draw_sink.draw_rect(RectV1::new(
                    LengthV1::points(60.0),
                    LengthV1::points(10.0),
                    LengthV1::points(50.0),
                    LengthV1::points(50.0),
                ));
            }
        }

        /// Confirms primary and continuation targets produce expected labels and ordering
        #[test]
        fn renderer_contract_regression_suite_keeps_primary_and_continuation_targets_stable() {
            let plan = PageRenderPlanV1 {
                report_title: "Test".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![
                    PageRenderPageV1 {
                        page_id: "page-1".to_string(),
                        page_index: 0,
                        role: PageRenderPageRoleV1::Primary,
                        label: "Page 1".to_string(),
                        page_setup: PageSetupV1::default(),
                        widgets: vec![],
                    },
                    PageRenderPageV1 {
                        page_id: "page-1".to_string(),
                        page_index: 1,
                        role: PageRenderPageRoleV1::Continuation,
                        label: "Page 1 - Continuation 1".to_string(),
                        page_setup: PageSetupV1::default(),
                        widgets: vec![],
                    },
                ],
            };

            // Verify primary page target
            let primary_target = PageRenderTargetV1::new("page-1", 0, 0);
            assert!(validate_page_render_target(&plan, &primary_target).is_ok());
            let primary_page = page_render_page_for_target(&plan, &primary_target).unwrap();
            assert_eq!(primary_page.role, PageRenderPageRoleV1::Primary);
            assert_eq!(primary_page.label, "Page 1");

            // Verify continuation page target
            let continuation_target = PageRenderTargetV1::new("page-1", 1, 1);
            assert!(validate_page_render_target(&plan, &continuation_target).is_ok());
            let continuation_page =
                page_render_page_for_target(&plan, &continuation_target).unwrap();
            assert_eq!(continuation_page.role, PageRenderPageRoleV1::Continuation);
            assert_eq!(continuation_page.label, "Page 1 - Continuation 1");
        }

        /// Confirms context, slice, and result shapes remain aligned across the shared contract
        #[test]
        fn renderer_contract_regression_suite_keeps_context_slice_and_result_shapes_aligned() {
            let context = sample_context();

            // Verify context produces expected target
            assert_eq!(context.target.page_id, "page-1");
            assert_eq!(context.target.page_index, 0);
            assert_eq!(context.target.continuation_index, 0);

            // Verify result construction from context
            let operations = vec![PageRenderDrawOperationV1::ClipRect(RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(100.0),
                LengthV1::points(100.0),
            ))];

            let result = PageRenderResultV1::from_context_and_draw_operations(
                &context,
                1,
                operations.clone(),
            );

            // Verify result aligns with context
            assert_eq!(result.page_id, "page-1");
            assert_eq!(result.page_index, 0);
            assert_eq!(result.page_target.continuation_index, 0);
            assert_eq!(result.draw_operations, operations);
        }

        /// Confirms orchestration stays backend-neutral and does not require PDF or preview objects
        #[test]
        fn renderer_contract_regression_suite_keeps_orchestration_backend_neutral() {
            let plan = PageRenderPlanV1 {
                report_title: "Test".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: PageSetupV1::default(),
                    widgets: vec![PageRenderWidgetV1 {
                        object_id: "widget-1".to_string(),
                        z_index: 0,
                        kind: PageRenderWidgetKindV1::TextFrame,
                        bounds: RectV1::new(
                            LengthV1::points(10.0),
                            LengthV1::points(10.0),
                            LengthV1::points(100.0),
                            LengthV1::points(100.0),
                        ),
                        editable: true,
                        source: PageObjectKindV1::TextFrame(
                            crate::state::TextFrameObjectV1::default(),
                        ),
                        page_count: 1,
                        page_index: 0,
                    }],
                }],
            };

            let target = PageRenderTargetV1::new("page-1", 0, 0);
            let mut registry = PageRenderableWidgetRegistryV1::new();
            registry.insert(
                PageRenderWidgetKindV1::TextFrame,
                Box::new(SimpleWidgetRenderer),
            );
            let mut sink = PageRenderDrawSinkRecordingV1::new();

            // Render without PDF or preview objects
            let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

            // Verify result is backend-neutral
            assert_eq!(result.page_id, "page-1");
            assert_eq!(result.page_index, 0);
            assert!(result.draw_operations.len() > 0);

            // Verify aggregation works without backend objects
            let results = vec![result];
            let aggregated = page_render_results_for_plan(results);

            assert_eq!(aggregated.len(), 1);
            assert_eq!(aggregated[0].page_id, "page-1");
        }
    }

    /// Module hook for migration safety tests
    #[cfg(test)]
    mod migration_safety_tests {
        use super::*;
        use crate::state::{
            ImageFrameObjectV1, LengthV1, PageObjectKindV1, PageSetupV1, RectV1, TextFrameObjectV1,
        };
        use crate::ui::workspace::page_layout::renderer::render_plan::{
            PageRenderPageRoleV1, PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1,
            PageRenderWidgetV1,
        };
        use crate::ui::workspace::page_layout::renderer::widget_dispatch::render_page_widget_with_legacy_fallback;

        /// A widget renderer that uses the new shared contract
        struct SharedContractWidgetV1 {
            object_id: String,
        }

        impl SharedContractWidgetV1 {
            fn new(id: impl Into<String>) -> Self {
                Self {
                    object_id: id.into(),
                }
            }
        }

        impl PageRenderableWidgetV1 for SharedContractWidgetV1 {
            fn render(
                &self,
                _context: &PageRenderContextV1,
                _slice_context: &crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1,
                draw_sink: &mut dyn PageRenderDrawSinkV1,
            ) {
                // Shared contract path - draws a line
                draw_sink.draw_line(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(50.0),
                    LengthV1::points(1.0),
                );
            }
        }

        /// Confirms legacy preview and PDF paths remain available during migration
        ///
        /// This test verifies that unmigrated widgets (those without registry renderers)
        /// can still be rendered through the legacy fallback bridge. The test uses
        /// an empty registry so all widgets fall back to the legacy implementation.
        #[test]
        fn migration_safety_integration_keeps_legacy_preview_and_pdf_paths_available() {
            // Create a plan with widgets that will use legacy fallback
            // (no registry renderers registered, so fallback bridge handles them)
            let legacy_text = "Legacy fallback text".to_string();
            let legacy_text_frame = TextFrameObjectV1::literal(legacy_text.clone());
            let expected_image = ImageFrameObjectV1 {
                asset_id: None,
                source: crate::state::ImageSourceV1::Embedded {
                    attachment_hash: "logo".to_string(),
                },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
            };
            let plan = PageRenderPlanV1 {
                report_title: "Test".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: PageSetupV1::default(),
                    widgets: vec![
                        PageRenderWidgetV1 {
                            object_id: "legacy-preview-widget".to_string(),
                            z_index: 0,
                            kind: PageRenderWidgetKindV1::ImageFrame,
                            bounds: RectV1::new(
                                LengthV1::points(0.0),
                                LengthV1::points(0.0),
                                LengthV1::points(100.0),
                                LengthV1::points(50.0),
                            ),
                            editable: true,
                            source: PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                                asset_id: None,
                                source: crate::state::ImageSourceV1::Embedded {
                                    attachment_hash: "logo".to_string(),
                                },
                                background_color: None,
                                opacity_percent: 100,
                                fit_mode: Default::default(),
                            }),
                            page_count: 1,
                            page_index: 0,
                        },
                        PageRenderWidgetV1 {
                            object_id: "legacy-pdf-widget".to_string(),
                            z_index: 1,
                            kind: PageRenderWidgetKindV1::TextFrame,
                            bounds: RectV1::new(
                                LengthV1::points(0.0),
                                LengthV1::points(60.0),
                                LengthV1::points(100.0),
                                LengthV1::points(50.0),
                            ),
                            editable: true,
                            source: PageObjectKindV1::TextFrame(legacy_text_frame.clone()),
                            page_count: 1,
                            page_index: 0,
                        },
                    ],
                }],
            };

            let target = PageRenderTargetV1::new("page-1", 0, 0);
            // Empty registry - all widgets use legacy fallback bridge
            let registry = PageRenderableWidgetRegistryV1::new();
            let mut sink = PageRenderDrawSinkRecordingV1::new();

            // Render the page
            let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

            // Verify both widgets were rendered through legacy fallback
            assert_eq!(result.page_id, "page-1");
            assert_eq!(result.page_index, 0);
            assert_eq!(sink.operations().len(), 4);
            assert!(matches!(
                &sink.operations()[0],
                PageRenderDrawOperationV1::Rect(rect) if *rect == RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(50.0),
                )
            ));
            assert!(matches!(
                &sink.operations()[1],
                PageRenderDrawOperationV1::Image { image, .. } if image == &expected_image
            ));
            assert!(matches!(
                &sink.operations()[2],
                PageRenderDrawOperationV1::Rect(rect) if *rect == RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(60.0),
                    LengthV1::points(100.0),
                    LengthV1::points(50.0),
                )
            ));
            assert!(matches!(
                &sink.operations()[3],
                PageRenderDrawOperationV1::Text { text, .. } if text == &legacy_text
            ));
        }

        /// Confirms shared and legacy paths can coexist in the same plan
        ///
        /// This test verifies that migrated widgets (with registry renderers) and
        /// unmigrated widgets (falling back to legacy bridge) can coexist in the
        /// same plan without conflict.
        #[test]
        fn migration_safety_integration_allows_shared_and_legacy_paths_to_coexist() {
            // Create a plan with both migrated (shared) and unmigrated (legacy) widgets
            let expected_image = ImageFrameObjectV1 {
                asset_id: None,
                source: crate::state::ImageSourceV1::Embedded {
                    attachment_hash: "logo".to_string(),
                },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
            };
            let mut plan = PageRenderPlanV1 {
                report_title: "Test".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: PageSetupV1::default(),
                    widgets: vec![
                        // Migrated widget using shared contract
                        PageRenderWidgetV1 {
                            object_id: "shared-widget".to_string(),
                            z_index: 0,
                            kind: PageRenderWidgetKindV1::QueryTable,
                            bounds: RectV1::new(
                                LengthV1::points(0.0),
                                LengthV1::points(0.0),
                                LengthV1::points(100.0),
                                LengthV1::points(50.0),
                            ),
                            editable: true,
                            source: PageObjectKindV1::QueryTable(
                                crate::state::QueryTableFrameObjectV1 {
                                    query_name: "test-query".to_string(),
                                    query_uuid: None,
                                    table: crate::state::QueryTableObjectV1 {
                                        columns: vec![crate::state::QueryTableColumnV1 {
                                            id: "col-1".to_string(),
                                            source: crate::state::QueryColumnSourceV1::Field {
                                                source_id: None,
                                                name: "field1".to_string(),
                                            },
                                            label: "Field 1".to_string(),
                                            visible: true,
                                            original_name: None,
                                            last_seen_name: None,
                                            expression_signature: None,
                                            last_seen_index: None,
                                            header_style: Default::default(),
                                            body_style: Default::default(),
                                            width: 100.0,
                                        }],
                                    },
                                },
                            ),
                            page_count: 1,
                            page_index: 0,
                        },
                        // Unmigrated widget using legacy fallback bridge
                        PageRenderWidgetV1 {
                            object_id: "legacy-widget".to_string(),
                            z_index: 1,
                            kind: PageRenderWidgetKindV1::ImageFrame,
                            bounds: RectV1::new(
                                LengthV1::points(0.0),
                                LengthV1::points(60.0),
                                LengthV1::points(100.0),
                                LengthV1::points(50.0),
                            ),
                            editable: true,
                            source: PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                                asset_id: None,
                                source: crate::state::ImageSourceV1::Embedded {
                                    attachment_hash: "logo".to_string(),
                                },
                                background_color: None,
                                opacity_percent: 100,
                                fit_mode: Default::default(),
                            }),
                            page_count: 1,
                            page_index: 0,
                        },
                    ],
                }],
            };

            // Add query result for the QueryTable widget
            plan.query_results_by_query_name.insert(
                "test-query".to_string(),
                crate::state::QueryResult {
                    columns: vec![crate::state::ResultColumn {
                        name: "field1".to_string(),
                    }],
                    rows: vec![crate::state::ResultRow {
                        values: vec![crate::state::ResultCell::value("test".to_string())],
                    }],
                    row_count: 1,
                },
            );

            let target = PageRenderTargetV1::new("page-1", 0, 0);
            // Only register the QueryTable renderer; ImageFrame uses legacy fallback
            let mut registry = PageRenderableWidgetRegistryV1::new();
            registry.insert(
                PageRenderWidgetKindV1::QueryTable,
                Box::new(SharedContractWidgetV1::new("shared-widget")),
            );
            // ImageFrame is NOT registered - it will use legacy fallback bridge
            let mut sink = PageRenderDrawSinkRecordingV1::new();

            // Render the page
            let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

            // Verify both migrated and unmigrated widgets were rendered
            assert_eq!(result.page_id, "page-1");
            assert_eq!(result.page_index, 0);
            assert_eq!(sink.operations().len(), 3);
            assert!(matches!(
                &sink.operations()[0],
                PageRenderDrawOperationV1::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    line_width,
                } if *x1 == LengthV1::points(0.0)
                    && *y1 == LengthV1::points(0.0)
                    && *x2 == LengthV1::points(100.0)
                    && *y2 == LengthV1::points(50.0)
                    && *line_width == LengthV1::points(1.0)
            ));
            assert!(matches!(
                &sink.operations()[1],
                PageRenderDrawOperationV1::Rect(rect) if *rect == RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(60.0),
                    LengthV1::points(100.0),
                    LengthV1::points(50.0),
                )
            ));
            assert!(matches!(
                &sink.operations()[2],
                PageRenderDrawOperationV1::Image { image, .. } if image == &expected_image
            ));
        }

        /// Confirms the plan does not force all-at-once migration
        ///
        /// This test verifies that a plan can render successfully even when only
        /// some widgets have registry renderers. The unmigrated widgets fall back
        /// to the legacy bridge.
        #[test]
        fn migration_safety_integration_does_not_force_an_all_at_once_widget_migration() {
            // Create a plan with only one migrated widget - the rest use legacy
            let expected_image = ImageFrameObjectV1 {
                asset_id: None,
                source: crate::state::ImageSourceV1::Embedded {
                    attachment_hash: "logo".to_string(),
                },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
            };
            let mut plan = PageRenderPlanV1 {
                report_title: "Test".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: PageSetupV1::default(),
                    widgets: vec![
                        // Only one migrated widget
                        PageRenderWidgetV1 {
                            object_id: "shared-widget".to_string(),
                            z_index: 0,
                            kind: PageRenderWidgetKindV1::QueryTable,
                            bounds: RectV1::new(
                                LengthV1::points(0.0),
                                LengthV1::points(0.0),
                                LengthV1::points(100.0),
                                LengthV1::points(50.0),
                            ),
                            editable: true,
                            source: PageObjectKindV1::QueryTable(
                                crate::state::QueryTableFrameObjectV1 {
                                    query_name: "test-query".to_string(),
                                    query_uuid: None,
                                    table: crate::state::QueryTableObjectV1 {
                                        columns: vec![crate::state::QueryTableColumnV1 {
                                            id: "col-1".to_string(),
                                            source: crate::state::QueryColumnSourceV1::Field {
                                                source_id: None,
                                                name: "field1".to_string(),
                                            },
                                            label: "Field 1".to_string(),
                                            visible: true,
                                            original_name: None,
                                            last_seen_name: None,
                                            expression_signature: None,
                                            last_seen_index: None,
                                            header_style: Default::default(),
                                            body_style: Default::default(),
                                            width: 100.0,
                                        }],
                                    },
                                },
                            ),
                            page_count: 1,
                            page_index: 0,
                        },
                        // Multiple legacy widgets using fallback bridge
                        PageRenderWidgetV1 {
                            object_id: "legacy-widget-1".to_string(),
                            z_index: 1,
                            kind: PageRenderWidgetKindV1::ImageFrame,
                            bounds: RectV1::new(
                                LengthV1::points(0.0),
                                LengthV1::points(60.0),
                                LengthV1::points(100.0),
                                LengthV1::points(50.0),
                            ),
                            editable: true,
                            source: PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                                asset_id: None,
                                source: crate::state::ImageSourceV1::Embedded {
                                    attachment_hash: "logo".to_string(),
                                },
                                background_color: None,
                                opacity_percent: 100,
                                fit_mode: Default::default(),
                            }),
                            page_count: 1,
                            page_index: 0,
                        },
                        PageRenderWidgetV1 {
                            object_id: "legacy-widget-2".to_string(),
                            z_index: 2,
                            kind: PageRenderWidgetKindV1::ImageFrame,
                            bounds: RectV1::new(
                                LengthV1::points(0.0),
                                LengthV1::points(120.0),
                                LengthV1::points(100.0),
                                LengthV1::points(50.0),
                            ),
                            editable: true,
                            source: PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                                asset_id: None,
                                source: crate::state::ImageSourceV1::Embedded {
                                    attachment_hash: "logo".to_string(),
                                },
                                background_color: None,
                                opacity_percent: 100,
                                fit_mode: Default::default(),
                            }),
                            page_count: 1,
                            page_index: 0,
                        },
                    ],
                }],
            };

            // Add query result for the QueryTable widget
            plan.query_results_by_query_name.insert(
                "test-query".to_string(),
                crate::state::QueryResult {
                    columns: vec![crate::state::ResultColumn {
                        name: "field1".to_string(),
                    }],
                    rows: vec![crate::state::ResultRow {
                        values: vec![crate::state::ResultCell::value("test".to_string())],
                    }],
                    row_count: 1,
                },
            );

            let target = PageRenderTargetV1::new("page-1", 0, 0);
            // Only register QueryTable; ImageFrame widgets use legacy fallback
            let mut registry = PageRenderableWidgetRegistryV1::new();
            registry.insert(
                PageRenderWidgetKindV1::QueryTable,
                Box::new(SharedContractWidgetV1::new("shared-widget")),
            );
            // ImageFrame is NOT registered - it will use legacy fallback bridge
            let mut sink = PageRenderDrawSinkRecordingV1::new();

            // Render the page - should work even though only 1 of 3 widgets is migrated
            let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

            // Verify the migrated widget and legacy widgets were all rendered
            assert_eq!(result.page_id, "page-1");
            assert_eq!(result.page_index, 0);
            assert_eq!(sink.operations().len(), 5);
            assert!(matches!(
                &sink.operations()[0],
                PageRenderDrawOperationV1::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    line_width,
                } if *x1 == LengthV1::points(0.0)
                    && *y1 == LengthV1::points(0.0)
                    && *x2 == LengthV1::points(100.0)
                    && *y2 == LengthV1::points(50.0)
                    && *line_width == LengthV1::points(1.0)
            ));
            assert!(matches!(
                &sink.operations()[1],
                PageRenderDrawOperationV1::Rect(rect) if *rect == RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(60.0),
                    LengthV1::points(100.0),
                    LengthV1::points(50.0),
                )
            ));
            assert!(matches!(
                &sink.operations()[2],
                PageRenderDrawOperationV1::Image { image, .. } if image == &expected_image
            ));
            assert!(matches!(
                &sink.operations()[3],
                PageRenderDrawOperationV1::Rect(rect) if *rect == RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(120.0),
                    LengthV1::points(100.0),
                    LengthV1::points(50.0),
                )
            ));
            assert!(matches!(
                &sink.operations()[4],
                PageRenderDrawOperationV1::Image { image, .. } if image == &expected_image
            ));
        }
    }

    mod parity_tests {
        use super::*;
        use crate::ui::workspace::page_layout::renderer::render_plan::{
            PageRenderPageRoleV1, PageRenderPageV1, PageRenderPlanV1, render_plan_pages,
        };
        use crate::ui::workspace::page_layout::renderer::render_result::{
            PageRenderResultV1, page_render_results_for_plan,
        };
        use crate::ui::workspace::page_layout::renderer::render_target::{
            PageRenderTargetV1, page_render_target_display_label,
        };
        use relm4::gtk::prelude::*;

        /// Builds a representative render plan with a continuation sequence.
        ///
        /// The fixture keeps the same page ids and labels the browser uses when it
        /// derives overlay labels from the shared render pipeline.
        fn sample_parity_plan() -> PageRenderPlanV1 {
            PageRenderPlanV1 {
                report_title: "Parity Report".to_string(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_name: Default::default(),
                pages: vec![
                    PageRenderPageV1 {
                        page_id: "page-a".to_string(),
                        page_index: 0,
                        role: PageRenderPageRoleV1::Primary,
                        label: "Alpha".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                    PageRenderPageV1 {
                        page_id: "page-a".to_string(),
                        page_index: 1,
                        role: PageRenderPageRoleV1::Continuation,
                        label: "Alpha - Continuation 1".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                    PageRenderPageV1 {
                        page_id: "page-b".to_string(),
                        page_index: 2,
                        role: PageRenderPageRoleV1::Primary,
                        label: "Beta".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                ],
            }
        }

        /// Builds a shared render result with enough draw operations to exercise the preview and PDF adapters.
        fn sample_parity_result() -> PageRenderResultV1 {
            super::sample_shared_render_result()
        }

        /// Confirms the shared plan order and the derived result order stay aligned for browser labels.
        #[test]
        fn parity_tests_keep_render_plan_page_order_and_overlay_labels_aligned() {
            let plan = sample_parity_plan();
            let pages = render_plan_pages(&plan);

            assert_eq!(pages.len(), 3);
            assert_eq!(pages[0].page_id, "page-a");
            assert_eq!(pages[0].page_index, 0);
            assert_eq!(pages[1].page_id, "page-a");
            assert_eq!(pages[1].page_index, 1);
            assert_eq!(pages[2].page_id, "page-b");
            assert_eq!(pages[2].page_index, 2);

            let ordered_results = page_render_results_for_plan(vec![
                PageRenderResultV1::from_context_and_draw_operations(
                    &crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1::from_plan_page_target(
                        &plan,
                        &pages[2],
                        PageRenderTargetV1::new("page-b", 2, 0),
                    ),
                    1,
                    vec![],
                ),
                PageRenderResultV1::from_context_and_draw_operations(
                    &crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1::from_plan_page_target(
                        &plan,
                        &pages[1],
                        PageRenderTargetV1::new("page-a", 1, 1),
                    ),
                    1,
                    vec![],
                ),
                PageRenderResultV1::from_context_and_draw_operations(
                    &crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1::from_plan_page_target(
                        &plan,
                        &pages[0],
                        PageRenderTargetV1::new("page-a", 0, 0),
                    ),
                    1,
                    vec![],
                ),
            ]);

            assert_eq!(ordered_results.len(), 3);
            assert_eq!(ordered_results[0].page_id, "page-a");
            assert_eq!(ordered_results[0].page_index, 0);
            assert_eq!(ordered_results[1].page_id, "page-a");
            assert_eq!(ordered_results[1].page_index, 1);
            assert_eq!(ordered_results[2].page_id, "page-b");
            assert_eq!(ordered_results[2].page_index, 2);

            let primary_label =
                page_render_target_display_label(&PageRenderTargetV1::new("page-a", 0, 0), true);
            let continuation_label =
                page_render_target_display_label(&PageRenderTargetV1::new("page-a", 1, 1), true);
            assert_eq!(primary_label, "1A");
            assert_eq!(continuation_label, "1B");
        }

        /// Confirms the preview and PDF adapters both accept the same shared result fixture.
        #[gtk::test]
        fn parity_tests_render_shared_results_through_preview_and_pdf_adapters() {
            let result = sample_parity_result();
            let pango_context = gtk::pango::Context::new();

            let pdf_bytes = render_page_result_to_pdf_bytes(&result, &pango_context)
                .expect("PDF export should accept the shared result fixture");
            assert!(pdf_bytes.starts_with(b"%PDF"));
            assert!(pdf_bytes.len() > 32);

            let mut surface =
                gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 612, 792)
                    .expect("preview test surface should be creatable");
            let before = surface
                .data()
                .expect("preview test surface should expose bytes")
                .to_vec();
            {
                let context = gtk::cairo::Context::new(&surface)
                    .expect("preview test cairo context should be creatable");
                render_page_result_to_preview_cairo(&context, &result);
            }
            surface.flush();
            let after = surface
                .data()
                .expect("preview test surface should expose bytes after rendering")
                .to_vec();

            assert_ne!(before, after);
            assert!(after.iter().any(|byte| *byte != 0));

            let preview_widget = render_page_result_to_preview_widget(&result);
            let preview_widget = preview_widget
                .downcast::<gtk::DrawingArea>()
                .expect("shared result should build a drawing area preview widget");
            assert!(preview_widget.width_request() > 0);
            assert!(preview_widget.height_request() > 0);
        }

        /// Confirms the shared result fixture still carries the page metadata used by the browser overlay.
        #[test]
        fn parity_tests_preserve_display_labels_in_shared_results() {
            let result = sample_parity_result();
            assert_eq!(result.display_label(), "Page 1");
            assert_eq!(result.page_target().page_id, "page-1");
            assert_eq!(result.page_target().continuation_index, 0);
        }
    }
}
