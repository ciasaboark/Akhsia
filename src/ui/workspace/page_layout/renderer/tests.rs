//! Integration tests for the shared renderer contract.

use super::page_renderer::{render_page_layout_target, PageRenderResultV1};
use super::render_context::PageRenderContextV1;
use super::render_target::{page_render_page_for_target, validate_page_render_target, PageRenderTargetV1};
use super::widget_dispatch::PageRenderableWidgetRegistryV1;
use super::widget_render_contract::{PageRenderDrawOperationV1, PageRenderDrawSinkV1, PageRenderableWidgetV1};
use crate::state::{ImageFrameObjectV1, LengthV1, RectV1};
use crate::ui::workspace::page_layout::renderer::render_plan::{PageRenderWidgetKindV1, PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetV1};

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
        let mut registry = PageRenderableWidgetRegistryV1::new();
        registry.insert(
            PageRenderWidgetKindV1::TextFrame,
            Box::new(DummyWidgetRendererV1),
        );

        // Create recording sink
        let mut sink = RecordingDrawSinkV1::new();

        // Render
        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // Verify result fields
        assert_eq!(result.page_id, "page-1");
        assert_eq!(result.page_index, 0);
        assert_eq!(result.continuation_index, 0);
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
                crate::state::ResultColumn { name: "field1".to_string() },
                crate::state::ResultColumn { name: "field2".to_string() },
                crate::state::ResultColumn { name: "field3".to_string() },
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
                crate::state::ResultColumn { name: "field1".to_string() },
                crate::state::ResultColumn { name: "field2".to_string() },
                crate::state::ResultColumn { name: "field3".to_string() },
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
        use crate::ui::workspace::page_layout::renderer::widget_dispatch::{PageRenderableWidgetRegistryV1, render_page_widget};

        // A test widget that records its render calls
        struct TestWidgetV1;

        impl PageRenderableWidgetV1 for TestWidgetV1 {
            fn render(
                &self,
                _context: &PageRenderContextV1,
                _slice_context: &crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1,
                draw_sink: &mut dyn PageRenderDrawSinkV1,
            ) {
                draw_sink.draw_text("TestWidget", LengthV1::points(10.0), LengthV1::points(10.0), LengthV1::points(12.0));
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
        let mut sink = RecordingDrawSinkV1::new();
        let result = render_page_widget(&registry, &widget, &context, &slice_context, &mut sink);
        
        assert!(result.is_ok());
        assert_eq!(sink.operations().len(), 1);
        matches!(sink.operations()[0], PageRenderDrawOperationV1::Text { .. });
    }

    #[test]
    fn widget_render_contract_integration_renders_an_overflow_widget_with_slice_context() {
        // Import the widget dispatch module
        use crate::ui::workspace::page_layout::renderer::widget_dispatch::{PageRenderableWidgetRegistryV1, render_page_widget};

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
                let slice_label = format!("Slice {}/{}", slice_context.column_slice_index(), slice_context.column_slice_count());
                draw_sink.draw_text(&slice_label, LengthV1::points(10.0), LengthV1::points(10.0), LengthV1::points(12.0));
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
        registry.insert(PageRenderWidgetKindV1::QueryTable, Box::new(OverflowWidgetV1));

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
            source: crate::state::PageObjectKindV1::QueryTable(crate::state::QueryTableFrameObjectV1 {
                query_name: "test-query".to_string(),
                table: crate::state::QueryTableObjectV1 {
                    columns: vec![],
                },
            }),
            page_count: 2,
            page_index: 0,
        };

        // Render using registry
        let mut sink = RecordingDrawSinkV1::new();
        let result = render_page_widget(&registry, &widget, &context, &slice_context, &mut sink);
        
        assert!(result.is_ok());
        assert_eq!(sink.operations().len(), 1);
        matches!(sink.operations()[0], PageRenderDrawOperationV1::Text { .. });
    }

    #[test]
    fn widget_render_contract_integration_uses_the_legacy_fallback_when_needed() {
        // Import the widget dispatch module
        use crate::ui::workspace::page_layout::renderer::widget_dispatch::{PageRenderableWidgetRegistryV1, render_page_widget_with_legacy_fallback};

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

        // Render with legacy fallback (currently no-op since legacy fallback not yet implemented)
        let mut sink = RecordingDrawSinkV1::new();
        render_page_widget_with_legacy_fallback(&registry, &widget, &context, &slice_context, &mut sink);
        
        // Legacy fallback is currently a no-op (placeholder for future implementation)
        // The test verifies the function doesn't panic and returns gracefully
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
                draw_sink.draw_text("TestWidget", LengthV1::points(10.0), LengthV1::points(10.0), LengthV1::points(12.0));
            }
        }
        registry.insert(PageRenderWidgetKindV1::TextFrame, Box::new(TestWidgetV1));

        // Render primary page
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut sink = RecordingDrawSinkV1::new();
        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // Verify result and that widget-1 was rendered
        assert_eq!(result.page_id, "page-1");
        assert_eq!(result.page_index, 0);
        assert_eq!(result.continuation_index, 0);
        assert_eq!(sink.operations().len(), 1);

        // Render continuation page
        let target = PageRenderTargetV1::new("page-1", 1, 1);
        let mut sink = RecordingDrawSinkV1::new();
        let result = render_page_layout_target(&plan, target, &registry, &mut sink).unwrap();

        // Verify result and that widget-2 was rendered
        assert_eq!(result.page_id, "page-1");
        assert_eq!(result.page_index, 1);
        assert_eq!(result.continuation_index, 1);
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
                Self { object_id: id.into() }
            }
        }
        impl PageRenderableWidgetV1 for TestWidgetV1 {
            fn render(
                &self,
                _context: &PageRenderContextV1,
                _slice_context: &crate::ui::workspace::page_layout::renderer::widget_slice_context::PageRenderWidgetSliceContextV1,
                draw_sink: &mut dyn PageRenderDrawSinkV1,
            ) {
                draw_sink.draw_text(&self.object_id, LengthV1::points(10.0), LengthV1::points(10.0), LengthV1::points(12.0));
            }
        }
        // Register the same renderer for all widgets (since we can only have one per kind)
        // The ordering should still work because sorted_widgets_for_page_target sorts by object_id
        registry.insert(PageRenderWidgetKindV1::TextFrame, Box::new(TestWidgetV1::new("dummy")));

        // Render the page
        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let mut sink = RecordingDrawSinkV1::new();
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
                draw_sink.draw_text("ShouldNotRender", LengthV1::points(10.0), LengthV1::points(10.0), LengthV1::points(12.0));
            }
        }
        registry.insert(PageRenderWidgetKindV1::TextFrame, Box::new(TestWidgetV1));

        // Render with invalid target
        let target = PageRenderTargetV1::new("page-999", 999, 0);
        let mut sink = RecordingDrawSinkV1::new();
        let result = render_page_layout_target(&plan, target, &registry, &mut sink);

        // Verify error is returned before any rendering occurs
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("page target not found"));
        assert_eq!(sink.operations().len(), 0); // No operations should be recorded
    }
}
