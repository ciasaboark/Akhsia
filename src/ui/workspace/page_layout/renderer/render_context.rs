//! Shared page-render context for widget renderers.

use std::collections::HashMap;

use crate::state::{PageSetupV1, QueryResult, RectV1, ReportAssetsV1, ReportAttachmentsV1};

use super::render_target::PageRenderTargetV1;
use crate::ui::workspace::page_layout::renderer::render_plan::{
    PageRenderPageRoleV1, PageRenderPageV1,
};

/// Shared page-render context that every widget renderer receives.
///
/// This context carries all the data needed for widget rendering without
/// exposing backend-specific details like Cairo, pdf-writer, GTK, textures,
/// or other rendering types.
#[derive(Debug, Clone, PartialEq)]
pub struct PageRenderContextV1 {
    /// The page target identifying which page slice is being rendered.
    pub(crate) target: PageRenderTargetV1,
    /// User-visible label for the current page.
    pub(crate) display_label: String,
    /// Page setup used to determine paper size and margins.
    pub(crate) page_setup: PageSetupV1,
    /// Render bounds of the page in points.
    pub(crate) page_bounds: RectV1,
    /// Title of the report being rendered.
    pub(crate) report_title: String,
    /// Report file path used to resolve relative linked images.
    pub(crate) report_file_path: Option<std::path::PathBuf>,
    /// Embedded image assets available to image widgets during rendering.
    pub(crate) assets: ReportAssetsV1,
    /// Embedded attachments available to image widgets during rendering.
    pub(crate) attachments: ReportAttachmentsV1,
    /// Live query results keyed by query name for query-table body rendering.
    pub(crate) query_results_by_query_id: HashMap<String, QueryResult>,
    /// Stable page definition ID.
    pub(crate) page_id: String,
    /// Zero-based page index in the derived plan.
    pub(crate) page_index: usize,
    /// Role of this page within a horizontal continuation sequence.
    pub(crate) page_role: PageRenderPageRoleV1,
}

impl PageRenderContextV1 {
    /// Creates a new render context from the render plan, derived page, and target.
    ///
    /// # Arguments
    ///
    /// * `plan` - The page render plan containing report-level data.
    /// * `page` - The derived page being rendered.
    /// * `target` - The page render target identifying the specific slice.
    pub fn from_plan_page_target(
        plan: &super::render_plan::PageRenderPlanV1,
        page: &PageRenderPageV1,
        target: PageRenderTargetV1,
    ) -> Self {
        let page_bounds = Self::compute_page_bounds(&page.page_setup);

        Self {
            target,
            display_label: page.label.clone(),
            page_setup: page.page_setup.clone(),
            page_bounds,
            report_title: plan.report_title.clone(),
            report_file_path: plan.report_file_path.clone(),
            assets: plan.assets.clone(),
            attachments: plan.attachments.clone(),
            query_results_by_query_id: plan.query_results_by_query_id.clone(),
            page_id: page.page_id.clone(),
            page_index: page.page_index,
            page_role: page.role,
        }
    }

    /// Returns the display label for the current page.
    pub fn display_label(&self) -> &str {
        &self.display_label
    }

    /// Computes the page bounds in points from the page setup.
    fn compute_page_bounds(page_setup: &PageSetupV1) -> RectV1 {
        // Get page size in points
        let (width, height) = crate::ui::workspace::page_layout::common::geometry::page_size_points(
            page_setup,
            &crate::state::PageDefinitionV1::default(),
        );

        // Create bounds with margins
        let left_margin = crate::state::length_to_points(page_setup.margins.left);
        let top_margin = crate::state::length_to_points(page_setup.margins.top);
        let right_margin = crate::state::length_to_points(page_setup.margins.right);
        let bottom_margin = crate::state::length_to_points(page_setup.margins.bottom);

        // Compute usable area within margins
        let x = crate::state::LengthV1::points(left_margin);
        let y = crate::state::LengthV1::points(top_margin);
        let width_points = width - left_margin - right_margin;
        let height_points = height - top_margin - bottom_margin;

        RectV1::new(
            x,
            y,
            crate::state::LengthV1::points(width_points),
            crate::state::LengthV1::points(height_points),
        )
    }

    /// Returns the page role for the current page.
    pub fn page_role(&self) -> PageRenderPageRoleV1 {
        self.page_role
    }

    /// Returns the page setup for the current page.
    pub fn page_setup(&self) -> &PageSetupV1 {
        &self.page_setup
    }

    /// Returns the page bounds for the current page.
    pub fn page_bounds(&self) -> &RectV1 {
        &self.page_bounds
    }

    /// Returns the report title.
    pub fn report_title(&self) -> &str {
        &self.report_title
    }

    /// Returns the report file path.
    pub fn report_file_path(&self) -> Option<&std::path::Path> {
        self.report_file_path.as_deref()
    }

    /// Returns the embedded image assets.
    pub fn assets(&self) -> &ReportAssetsV1 {
        &self.assets
    }

    /// Returns the embedded attachments.
    pub fn attachments(&self) -> &ReportAttachmentsV1 {
        &self.attachments
    }

    /// Returns the query result for the given query name, if it exists.
    pub fn query_result(&self, query_name: &str) -> Option<&QueryResult> {
        self.query_results_by_query_id.get(query_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{PageOrientationV1, PageSetupV1, PaperSizeV1};

    #[test]
    fn page_render_context_copies_plan_level_data_for_the_requested_page() {
        let mut plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test Report".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: Some(std::path::PathBuf::from("/test/report.pdf")),
            query_results_by_query_id: HashMap::new(),
            pages: Vec::new(),
        };

        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup: PageSetupV1::default(),
            widgets: Vec::new(),
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);

        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);

        assert_eq!(context.report_title, "Test Report");
        assert_eq!(
            context.report_file_path,
            Some(std::path::PathBuf::from("/test/report.pdf"))
        );
    }

    #[test]
    fn page_render_context_uses_the_page_setup_to_compute_page_bounds() {
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let mut page_setup = PageSetupV1::default();
        page_setup.paper_size = PaperSizeV1::Letter;
        page_setup.orientation = PageOrientationV1::Portrait;

        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
            page_id: "page-1".to_string(),
            page_index: 0,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
            label: "Page 1".to_string(),
            page_setup,
            widgets: Vec::new(),
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);

        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);

        // Letter portrait is 612 x 792 points
        // With default 0.25 inch margins (18 points), usable area is 576 x 756
        assert!((context.page_bounds.width.value - 576.0).abs() < f64::EPSILON);
        assert!((context.page_bounds.height.value - 756.0).abs() < f64::EPSILON);
    }

    #[test]
    fn page_render_context_is_constructible_without_backend_specific_dependencies() {
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: PageSetupV1::default(),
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
            page_setup: PageSetupV1::default(),
            widgets: Vec::new(),
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);

        // This test compiles if the context can be constructed without any backend types
        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);

        // Verify context was created successfully
        assert_eq!(context.display_label, "Page 1");
    }

    #[test]
    fn page_render_context_display_label_and_role_accessors_return_the_requested_page_data() {
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Continuation,
                label: "Page 1 - Continuation 1".to_string(),
                page_setup: PageSetupV1::default(),
                widgets: Vec::new(),
            }],
        };
        let page = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
            page_id: "page-1".to_string(),
            page_index: 1,
            role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Continuation,
            label: "Page 1 - Continuation 1".to_string(),
            page_setup: PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 1, 1);

        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);

        assert_eq!(context.display_label(), "Page 1 - Continuation 1");
        assert_eq!(context.page_role(), PageRenderPageRoleV1::Continuation);
    }

    #[test]
    fn page_render_context_exposes_page_setup_bounds_title_and_report_file_path() {
        let mut page_setup = PageSetupV1::default();
        page_setup.paper_size = PaperSizeV1::Letter;
        page_setup.orientation = PageOrientationV1::Portrait;

        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test Report".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: Some(std::path::PathBuf::from("/test/report.pdf")),
            query_results_by_query_id: HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup,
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
            page_setup: PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);

        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);

        assert_eq!(context.report_title(), "Test Report");
        assert_eq!(
            context.report_file_path(),
            Some(std::path::Path::new("/test/report.pdf"))
        );
        assert!(context.page_bounds().width.value > 0.0);
        assert!(context.page_bounds().height.value > 0.0);
    }

    #[test]
    fn page_render_context_returns_query_results_by_query_id() {
        let mut query_results = HashMap::new();
        let result = QueryResult {
            columns: Vec::new(),
            rows: Vec::new().into(),
            row_count: 0,
        };
        query_results.insert("users".to_string(), result);

        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: query_results,
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: PageSetupV1::default(),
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
            page_setup: PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);

        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);

        assert!(context.query_result("users").is_some());
        assert!(context.query_result("nonexistent").is_none());
    }

    #[test]
    fn page_render_context_exposes_assets_and_attachments() {
        let plan = crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            document_info: Default::default(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_id: HashMap::new(),
            pages: vec![crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageV1 {
number_label:  String::new(),
row_number: 0,
page_set_name: String::new(),
                page_id: "page-1".to_string(),
                page_index: 0,
                role: crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPageRoleV1::Primary,
                label: "Page 1".to_string(),
                page_setup: PageSetupV1::default(),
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
            page_setup: PageSetupV1::default(),
            widgets: Vec::new(),
        };
        let target = PageRenderTargetV1::new("page-1", 0, 0);

        let context = PageRenderContextV1::from_plan_page_target(&plan, &page, target);

        assert!(context.assets().is_empty());
        assert!(context.attachments().is_empty());
    }
}
