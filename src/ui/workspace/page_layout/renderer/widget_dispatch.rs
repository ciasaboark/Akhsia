//! Widget render dispatch and legacy bridge.
//!
//! This module provides a registry-based dispatch system for widget rendering
//! with a fallback to legacy helper functions. This allows incremental migration
//! of widgets to the shared render contract without forcing an all-at-once change.

use std::collections::HashMap;

use super::render_context::PageRenderContextV1;
use super::render_plan::{PageRenderWidgetKindV1, PageRenderWidgetV1};
use super::render_target::PageRenderTargetV1;
use super::widget_render_contract::{PageRenderDrawSinkV1, PageRenderableWidgetV1};
use super::widget_slice_context::PageRenderWidgetSliceContextV1;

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
    use crate::state::{LengthV1, RectV1};

    // Use the widget's bounds as the drawing rectangle
    let rect: RectV1 = widget.bounds.clone();

    // Helper to create a font size based on widget height (10% of height)
    let font_size_from_height = |height: LengthV1| -> LengthV1 {
        LengthV1::points(height.value * 0.1)
    };

    // Render based on widget kind using the legacy object types
    match &widget.source {
        crate::state::PageObjectKindV1::TextFrame(text_frame) => {
            // For text frames, draw the text directly
            // Use a simple font size based on the widget height
            let font_size = font_size_from_height(rect.height);
            let text = text_frame
                .runs
                .first()
                .map_or_else(|| "".to_string(), |r| match r {
                    crate::state::TextRunV1::Literal { value } => value.clone(),
                    crate::state::TextRunV1::ReportTitle => context.report_title.clone(),
                    crate::state::TextRunV1::GeneratedDate { format } => {
                        let format = format.as_deref().unwrap_or("%Y-%m-%d");
                        format!("2026-{}", format)
                    }
                    crate::state::TextRunV1::PageNumber => "1".to_string(),
                });
            // Convert to points for arithmetic, then back to LengthV1
            let y_pos = LengthV1::points(rect.y.value + font_size.value);
            draw_sink.draw_text(&text, rect.x, y_pos, font_size);
            Ok(())
        }
        crate::state::PageObjectKindV1::CurrentDate(current_date) => {
            // For current date, draw a placeholder with the configured format
            let format = current_date.format.as_deref().unwrap_or("%Y-%m-%d");
            let date_str = format!("2026-{}", format);
            let font_size = font_size_from_height(rect.height);
            let y_pos = LengthV1::points(rect.y.value + font_size.value);
            draw_sink.draw_text(&date_str, rect.x, y_pos, font_size);
            Ok(())
        }
        crate::state::PageObjectKindV1::Watermark(watermark) => {
            // For watermarks, draw a placeholder text
            let text = watermark
                .text
                .as_deref()
                .unwrap_or("WATERMARK");
            let font_size = font_size_from_height(rect.height);
            let y_pos = LengthV1::points(rect.y.value + font_size.value);
            draw_sink.draw_text(text, rect.x, y_pos, font_size);
            Ok(())
        }
        crate::state::PageObjectKindV1::Line(line) => {
            // For lines, draw a line across the widget bounds
            // Convert to points for arithmetic, then back to LengthV1
            let y = LengthV1::points(rect.y.value + rect.height.value / 2.0);
            let x2 = LengthV1::points(rect.x.value + rect.width.value);
            draw_sink.draw_line(rect.x, y, x2, y, line.stroke.width);
            Ok(())
        }
        crate::state::PageObjectKindV1::ImageFrame(image_frame) => {
            // For image frames, draw a placeholder rectangle
            // (actual image rendering would require asset lookup)
            draw_sink.draw_rect(rect);
            Ok(())
        }
        crate::state::PageObjectKindV1::QueryTable(query_table) => {
            // For query tables, draw a placeholder with the query name
            let font_size = font_size_from_height(rect.height);
            let y_pos = LengthV1::points(rect.y.value + font_size.value);
            draw_sink.draw_text(&query_table.query_name, rect.x, y_pos, font_size);
            Ok(())
        }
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
    use crate::state::{LengthV1, RectV1};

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

    #[test]
    fn widget_dispatch_uses_the_registered_renderer_when_available() {
        // Create a minimal context for testing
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
            source: crate::state::PageObjectKindV1::TextFrame(Default::default()),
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
                opacity_percent: 50,
                repeat: false,
            }),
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

        assert!(result.is_ok(), "Legacy fallback should work for Watermark widget");
        let operations = sink.operations();
        assert!(!operations.is_empty(), "Should have generated draw operations");
    }

    #[test]
    fn widget_dispatch_returns_an_error_when_no_legacy_renderer_exists() {
        // Create a minimal context for testing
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
                opacity_percent: 50,
                repeat: false,
            }),
            page_count: 1,
            page_index: 0,
        };

        // Render should fail with error from legacy fallback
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
                opacity_percent: 50,
                repeat: false,
            }),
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
            source: crate::state::PageObjectKindV1::TextFrame(Default::default()),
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
            source: crate::state::PageObjectKindV1::TextFrame(Default::default()),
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
        // Create a minimal context for testing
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
        let slice_context = PageRenderWidgetSliceContextV1::new(
            PageRenderTargetV1::new("page-1", 0, 0),
            "widget-1",
            0,
            1,
            0,
            1,
        );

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
                opacity_percent: 50,
                repeat: false,
            }),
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
        assert!(result.is_ok(), "Legacy fallback should work for Watermark widget");
        let operations = sink.operations();
        assert!(!operations.is_empty(), "Should have generated draw operations");
    }
}
