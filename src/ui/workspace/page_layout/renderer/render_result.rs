//! Shared render-result type and helpers.

use crate::state::{PageSetupV1, RectV1};

use super::render_context::PageRenderContextV1;
use super::render_plan::PageRenderPageRoleV1;
use super::render_target::PageRenderTargetV1;
use super::widget_render_contract::PageRenderDrawOperationV1;

/// Result of a page render operation.
///
/// This type represents one completed render target and stores the ordered draw
/// operations that adapters will consume later. It is backend-neutral and does
/// not contain any backend-specific output objects.
#[derive(Debug, Clone)]
pub struct PageRenderResultV1 {
    /// The page target that was rendered.
    #[cfg_attr(not(test), allow(dead_code))]
    pub page_target: PageRenderTargetV1,
    /// The page ID that was rendered.
    #[cfg_attr(not(test), allow(dead_code))]
    pub page_id: String,
    /// The page index that was rendered.
    #[cfg_attr(not(test), allow(dead_code))]
    pub page_index: usize,
    /// The page role within a horizontal continuation sequence.
    #[cfg_attr(not(test), allow(dead_code))]
    pub page_role: PageRenderPageRoleV1,
    /// The display label for the rendered page.
    pub display_label: String,
    /// The page setup used to render this page.
    pub page_setup: PageSetupV1,
    /// The page bounds used to render this page.
    #[cfg_attr(not(test), allow(dead_code))]
    pub page_bounds: RectV1,
    /// The number of widgets rendered on this page.
    #[cfg_attr(not(test), allow(dead_code))]
    pub widget_count: usize,
    /// The list of draw operations that were emitted.
    pub draw_operations: Vec<PageRenderDrawOperationV1>,
}

impl PageRenderResultV1 {
    /// Creates a new render result from a render context and draw operations.
    ///
    /// This constructor copies the metadata from the supplied context and
    /// preserves the recorded draw operations in order.
    ///
    /// # Arguments
    ///
    /// * `context` - The render context containing page metadata.
    /// * `widget_count` - The number of widgets rendered.
    /// * `draw_operations` - The ordered list of draw operations to store.
    pub fn from_context_and_draw_operations(
        context: &PageRenderContextV1,
        widget_count: usize,
        draw_operations: Vec<PageRenderDrawOperationV1>,
    ) -> Self {
        Self {
            page_target: context.target.clone(),
            page_id: context.target.page_id.clone(),
            page_index: context.target.page_index,
            page_role: context.page_role(),
            display_label: context.display_label.clone(),
            page_setup: context.page_setup().clone(),
            page_bounds: context.page_bounds().clone(),
            widget_count,
            draw_operations,
        }
    }

    /// Returns the page target that was rendered.
    #[cfg(test)]
    pub fn page_target(&self) -> &PageRenderTargetV1 {
        &self.page_target
    }

    /// Returns the display label for the rendered page.
    #[cfg(test)]
    pub fn display_label(&self) -> &str {
        &self.display_label
    }

    /// Returns the page setup used to render this page.
    #[cfg(test)]
    pub fn page_setup(&self) -> &PageSetupV1 {
        &self.page_setup
    }

    /// Returns the page bounds used to render this page.
    #[cfg(test)]
    pub fn page_bounds(&self) -> &RectV1 {
        &self.page_bounds
    }
}

/// Aggregates page results into a full-plan sequence in render order.
///
/// This helper accepts a collection of single-page results and returns them
/// in render order. It preserves the order of the input collection, which
/// should already be in render order from the orchestration layer.
///
/// # Arguments
///
/// * `results` - A collection of single-page render results.
///
/// # Returns
///
/// Returns a vector of results sorted into render order by `page_index` first,
/// then by `continuation_index` within each page.
#[cfg(test)]
pub fn page_render_results_for_plan(
    mut results: Vec<PageRenderResultV1>,
) -> Vec<PageRenderResultV1> {
    results.sort_by(|a, b| {
        a.page_index.cmp(&b.page_index).then_with(|| {
            a.page_target
                .continuation_index
                .cmp(&b.page_target.continuation_index)
        })
    });
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{LengthV1, PaperSizeV1};

    #[test]
    fn page_render_result_carries_target_identity_and_label() {
        let context = PageRenderContextV1::from_plan_page_target(
            &crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
                report_title: "Test".to_string(),
                document_info: Default::default(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_id: Default::default(),
                pages: vec![
                    crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                        page_id: "page-1".to_string(),
                        page_index: 0,
                        role: PageRenderPageRoleV1::Primary,
                        label: "Page 1".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                ],
            },
            &crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            },
            PageRenderTargetV1::new("page-1", 0, 0),
        );

        let result = PageRenderResultV1::from_context_and_draw_operations(&context, 1, vec![]);

        assert_eq!(result.page_target.page_id, "page-1");
        assert_eq!(result.page_target.page_index, 0);
        assert_eq!(result.page_target.continuation_index, 0);
        assert_eq!(result.display_label, "Page 1");
    }

    #[test]
    fn page_render_result_carries_page_metadata_and_draw_operations_without_backend_objects() {
        let context = PageRenderContextV1::from_plan_page_target(
            &crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
                report_title: "Test".to_string(),
                document_info: Default::default(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_id: Default::default(),
                pages: vec![
                    crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                        page_id: "page-1".to_string(),
                        page_index: 0,
                        role: PageRenderPageRoleV1::Primary,
                        label: "Page 1".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                ],
            },
            &crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            },
            PageRenderTargetV1::new("page-1", 0, 0),
        );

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

        let result =
            PageRenderResultV1::from_context_and_draw_operations(&context, 1, operations.clone());

        assert_eq!(result.page_id, "page-1");
        assert_eq!(result.page_index, 0);
        assert_eq!(result.page_role, PageRenderPageRoleV1::Primary);
        assert_eq!(result.widget_count, 1);
        assert_eq!(result.draw_operations.len(), 2);
        assert_eq!(result.draw_operations, operations);
    }

    #[test]
    fn page_render_result_can_represent_a_single_page_target() {
        let context = PageRenderContextV1::from_plan_page_target(
            &crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
                report_title: "Test".to_string(),
                document_info: Default::default(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_id: Default::default(),
                pages: vec![
                    crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                        page_id: "page-1".to_string(),
                        page_index: 0,
                        role: PageRenderPageRoleV1::Continuation,
                        label: "Page 1 - Continuation 1".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                ],
            },
            &crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 1,
                role: PageRenderPageRoleV1::Continuation,
                label: "Page 1 - Continuation 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            },
            PageRenderTargetV1::new("page-1", 1, 1),
        );

        let result = PageRenderResultV1::from_context_and_draw_operations(&context, 2, vec![]);

        assert_eq!(result.page_target.page_id, "page-1");
        assert_eq!(result.page_target.page_index, 1);
        assert_eq!(result.page_target.continuation_index, 1);
        assert_eq!(result.page_id, "page-1");
        assert_eq!(result.page_index, 1);
        assert_eq!(result.page_role, PageRenderPageRoleV1::Continuation);
        assert_eq!(result.display_label, "Page 1 - Continuation 1");
        assert_eq!(result.widget_count, 2);
    }

    #[test]
    fn page_render_result_from_context_and_draw_operations_copies_metadata() {
        let context = PageRenderContextV1::from_plan_page_target(
            &crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
                report_title: "Test".to_string(),
                document_info: Default::default(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_id: Default::default(),
                pages: vec![
                    crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                        page_id: "page-1".to_string(),
                        page_index: 0,
                        role: PageRenderPageRoleV1::Primary,
                        label: "Page 1".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                ],
            },
            &crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            },
            PageRenderTargetV1::new("page-1", 0, 0),
        );

        let result = PageRenderResultV1::from_context_and_draw_operations(&context, 1, vec![]);

        assert_eq!(
            result.page_target(),
            &PageRenderTargetV1::new("page-1", 0, 0)
        );
        assert_eq!(result.display_label(), "Page 1");
        assert_eq!(
            result.page_setup().paper_size,
            context.page_setup().paper_size
        );
        assert_eq!(result.page_bounds().width, context.page_bounds().width);
    }

    #[test]
    fn page_render_result_accessors_return_the_expected_target_and_bounds() {
        let context = PageRenderContextV1::from_plan_page_target(
            &crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
                report_title: "Test".to_string(),
                document_info: Default::default(),
                assets: Default::default(),
                attachments: Default::default(),
                report_file_path: None,
                query_results_by_query_id: Default::default(),
                pages: vec![
                    crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                        page_id: "page-1".to_string(),
                        page_index: 0,
                        role: PageRenderPageRoleV1::Primary,
                        label: "Page 1".to_string(),
                        page_setup: Default::default(),
                        widgets: vec![],
                    },
                ],
            },
            &crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: Default::default(),
                widgets: vec![],
            },
            PageRenderTargetV1::new("page-1", 0, 0),
        );

        let result = PageRenderResultV1::from_context_and_draw_operations(&context, 1, vec![]);

        assert_eq!(result.page_target().page_id, "page-1");
        assert_eq!(result.display_label(), "Page 1");
        assert_eq!(result.page_bounds().width.value, 576.0);
    }

    #[test]
    fn page_render_results_for_plan_preserves_render_order() {
        let results = vec![
            PageRenderResultV1 {
                page_target: PageRenderTargetV1::new("page-1", 0, 0),
                page_id: "page-1".to_string(),
                page_index: 0,
                page_role: PageRenderPageRoleV1::Primary,
                display_label: "Page 1".to_string(),
                page_setup: Default::default(),
                page_bounds: RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                ),
                widget_count: 1,
                draw_operations: vec![],
            },
            PageRenderResultV1 {
                page_target: PageRenderTargetV1::new("page-1", 1, 1),
                page_id: "page-1".to_string(),
                page_index: 1,
                page_role: PageRenderPageRoleV1::Continuation,
                display_label: "Page 1 - Continuation 1".to_string(),
                page_setup: Default::default(),
                page_bounds: RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                ),
                widget_count: 1,
                draw_operations: vec![],
            },
        ];

        let aggregated = page_render_results_for_plan(results.clone());

        assert_eq!(aggregated.len(), 2);
        assert_eq!(aggregated[0].page_index, 0);
        assert_eq!(aggregated[1].page_index, 1);
    }

    #[test]
    fn page_render_results_for_plan_normalizes_out_of_order_results_into_render_order() {
        // Create results in reverse order (page 1 first, then page 0)
        let results = vec![
            PageRenderResultV1 {
                page_target: PageRenderTargetV1::new("page-2", 1, 0),
                page_id: "page-2".to_string(),
                page_index: 1,
                page_role: PageRenderPageRoleV1::Primary,
                display_label: "Page 2".to_string(),
                page_setup: Default::default(),
                page_bounds: RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                ),
                widget_count: 1,
                draw_operations: vec![],
            },
            PageRenderResultV1 {
                page_target: PageRenderTargetV1::new("page-1", 0, 0),
                page_id: "page-1".to_string(),
                page_index: 0,
                page_role: PageRenderPageRoleV1::Primary,
                display_label: "Page 1".to_string(),
                page_setup: Default::default(),
                page_bounds: RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                ),
                widget_count: 1,
                draw_operations: vec![],
            },
        ];

        let aggregated = page_render_results_for_plan(results);

        // Results should be sorted by page_index
        assert_eq!(aggregated.len(), 2);
        assert_eq!(aggregated[0].page_index, 0);
        assert_eq!(aggregated[1].page_index, 1);
    }

    #[test]
    fn page_render_results_for_plan_preserves_each_result_payload_after_normalization() {
        // Create results with specific metadata and operations
        let results = vec![
            PageRenderResultV1 {
                page_target: PageRenderTargetV1::new("page-1", 1, 1),
                page_id: "page-1".to_string(),
                page_index: 1,
                page_role: PageRenderPageRoleV1::Continuation,
                display_label: "Page 1 - Continuation 1".to_string(),
                page_setup: PageSetupV1 {
                    paper_size: PaperSizeV1::Letter,
                    ..Default::default()
                },
                page_bounds: RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                ),
                widget_count: 2,
                draw_operations: vec![PageRenderDrawOperationV1::ClipRect(RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                ))],
            },
            PageRenderResultV1 {
                page_target: PageRenderTargetV1::new("page-1", 0, 0),
                page_id: "page-1".to_string(),
                page_index: 0,
                page_role: PageRenderPageRoleV1::Primary,
                display_label: "Page 1".to_string(),
                page_setup: PageSetupV1 {
                    paper_size: PaperSizeV1::A4,
                    ..Default::default()
                },
                page_bounds: RectV1::new(
                    LengthV1::points(0.0),
                    LengthV1::points(0.0),
                    LengthV1::points(100.0),
                    LengthV1::points(100.0),
                ),
                widget_count: 1,
                draw_operations: vec![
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
                ],
            },
        ];

        let aggregated = page_render_results_for_plan(results);

        // Results should be sorted by page_index
        assert_eq!(aggregated.len(), 2);
        assert_eq!(aggregated[0].page_index, 0);
        assert_eq!(aggregated[1].page_index, 1);

        // Verify each result's payload is preserved
        assert_eq!(aggregated[0].page_id, "page-1");
        assert_eq!(aggregated[0].page_role, PageRenderPageRoleV1::Primary);
        assert_eq!(aggregated[0].display_label, "Page 1");
        assert_eq!(aggregated[0].widget_count, 1);
        assert_eq!(aggregated[0].draw_operations.len(), 2);

        assert_eq!(aggregated[1].page_id, "page-1");
        assert_eq!(aggregated[1].page_role, PageRenderPageRoleV1::Continuation);
        assert_eq!(aggregated[1].display_label, "Page 1 - Continuation 1");
        assert_eq!(aggregated[1].widget_count, 2);
        assert_eq!(aggregated[1].draw_operations.len(), 1);
    }
}
