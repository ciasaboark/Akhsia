use std::collections::HashMap;
use std::path::PathBuf;

use crate::state::{
    length_to_points, PageLayoutV1, PageObjectKindV1, PageObjectV1, PageSetupV1, QueryResult,
    RectV1, ReportAttachmentsV1, ReportAssetsV1,
};
use crate::ui::workspace::page_layout::common::query_table::query_table_total_page_count;

/// Shared print-oriented page composition used by preview and PDF export.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PageRenderPlanV1 {
    /// Title of the report being rendered.
    pub(crate) report_title: String,
    /// Embedded image assets available to image widgets during rendering.
    pub(crate) assets: ReportAssetsV1,
    /// Embedded attachments available to image widgets during rendering.
    pub(crate) attachments: ReportAttachmentsV1,
    /// Report file path used to resolve relative linked images.
    pub(crate) report_file_path: Option<PathBuf>,
    /// Live query results keyed by query name for query-table body rendering.
    pub(crate) query_results_by_query_name: HashMap<String, QueryResult>,
    /// Derived pages in the same order the report should render or print.
    pub(crate) pages: Vec<PageRenderPageV1>,
}

/// One rendered page in the derived print layout.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PageRenderPageV1 {
    /// Stable source page definition ID.
    pub(crate) page_id: String,
    /// Zero-based page index in the derived plan.
    pub(crate) page_index: usize,
    /// Role of this page within a horizontal continuation sequence.
    pub(crate) role: PageRenderPageRoleV1,
    /// User-visible label used by the editor and preview UI.
    pub(crate) label: String,
    /// Page setup used to determine paper size and margins.
    pub(crate) page_setup: PageSetupV1,
    /// Widgets rendered onto this page.
    pub(crate) widgets: Vec<PageRenderWidgetV1>,
}

/// Identifies whether a derived page is the first page or a continuation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageRenderPageRoleV1 {
    /// The first page in a page sequence.
    Primary,
    /// Any additional page in a page sequence.
    Continuation,
}

/// One widget captured for print-oriented rendering.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PageRenderWidgetV1 {
    /// Stable source object ID.
    pub(crate) object_id: String,
    /// Z-order used to keep rendering stable.
    pub(crate) z_index: i32,
    /// Widget kind used by the renderer.
    pub(crate) kind: PageRenderWidgetKindV1,
    /// Render bounds in page coordinates.
    pub(crate) bounds: RectV1,
    /// Whether the widget can be edited on this page.
    pub(crate) editable: bool,
    /// Original object payload needed by the downstream renderer.
    pub(crate) source: PageObjectKindV1,
    /// Total number of pages this widget spans horizontally.
    pub(crate) page_count: usize,
    /// Zero-based page index within the widget's horizontal sequence.
    pub(crate) page_index: usize,
}

/// Identifies the kind of widget that should be rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum PageRenderWidgetKindV1 {
    /// Text frame object.
    TextFrame,
    /// Current-date object.
    CurrentDate,
    /// Watermark object.
    Watermark,
    /// Line object.
    Line,
    /// Image frame object.
    ImageFrame,
    /// Query table object.
    QueryTable,
}

/// Human-readable error for render-plan derivation and validation failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PageRenderError {
    /// Human-readable message describing the render-plan failure.
    pub(crate) message: String,
}

impl PageRenderError {
    /// Creates a new render-plan error with the supplied message.
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Derives the shared page render plan from the persisted page layout.
pub(crate) fn derive_page_render_plan(
    report_title: &str,
    query_names: &[String],
    page_layout: &PageLayoutV1,
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&std::path::Path>,
    query_results: &[Option<&QueryResult>],
) -> Result<PageRenderPlanV1, PageRenderError> {
    let query_names = if query_names.is_empty() {
        vec![crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string()]
    } else {
        query_names.to_vec()
    };
    let query_results_by_query_name = query_names
        .iter()
        .enumerate()
        .filter_map(|(index, query_name)| {
            query_results
                .get(index)
                .and_then(|result| *result)
                .cloned()
                .map(|result| (query_name.clone(), result))
        })
        .collect::<HashMap<_, _>>();

    let pages = page_layout
        .page_definitions
        .iter()
        .enumerate()
        .map(|(page_index, page)| {
            let widgets = page_layout
                .objects
                .iter()
                .filter(|object| object.page_id == page.id && object.visible)
                .map(|object| render_widget_from_object(object, &query_results_by_query_name))
                .collect::<Vec<_>>();
            let page_count = widgets
                .iter()
                .map(|widget| widget.page_count.max(1))
                .max()
                .unwrap_or(1);

            let base_label = if page.name.trim().is_empty() {
                fallback_page_label(report_title, page_index)
            } else {
                page.name.clone()
            };

            let mut derived_pages = Vec::new();
            for continuation_index in 0..page_count {
                let mut page_widgets = widgets
                    .iter()
                    .filter(|widget| continuation_index < widget.page_count)
                    .cloned()
                    .map(|mut widget| {
                        widget.page_index = continuation_index;
                        widget.editable = widget.editable && continuation_index < widget.page_count;
                        widget
                    })
                    .collect::<Vec<_>>();
                page_widgets.sort_by(|left, right| {
                    left.source_order_key()
                        .cmp(&right.source_order_key())
                        .then_with(|| left.object_id.cmp(&right.object_id))
                });

                let label = if continuation_index == 0 {
                    base_label.clone()
                } else {
                    format!("{base_label} - Continuation {}", continuation_index + 1)
                };

                derived_pages.push(PageRenderPageV1 {
                    page_id: page.id.clone(),
                    page_index: page_index + continuation_index,
                    role: if continuation_index == 0 {
                        PageRenderPageRoleV1::Primary
                    } else {
                        PageRenderPageRoleV1::Continuation
                    },
                    label,
                    page_setup: page_layout.page_setup.clone(),
                    widgets: page_widgets,
                });
            }

            Ok(derived_pages)
        })
        .collect::<Result<Vec<_>, PageRenderError>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();

    Ok(PageRenderPlanV1 {
        report_title: report_title.to_string(),
        assets: assets.clone(),
        attachments: attachments.clone(),
        report_file_path: report_file_path.map(PathBuf::from),
        query_results_by_query_name,
        pages,
    })
}

/// Returns the derived render-plan page slice.
pub(crate) fn render_plan_pages(plan: &PageRenderPlanV1) -> &[PageRenderPageV1] {
    &plan.pages
}

/// Returns a render context for the requested page target.
///
/// # Arguments
///
/// * `plan` - The render plan containing the derived pages.
/// * `target` - The page target identifying which page slice to render.
///
/// # Returns
///
/// Returns `PageRenderError` if the page target does not exist in the plan.
pub fn render_plan_context_for_target(
    plan: &PageRenderPlanV1,
    target: &super::render_target::PageRenderTargetV1,
) -> Result<super::render_context::PageRenderContextV1, PageRenderError> {
    use crate::ui::workspace::page_layout::renderer::render_target::page_render_page_for_target;
    use crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1;

    let page = page_render_page_for_target(plan, target)?;
    let context = PageRenderContextV1::from_plan_page_target(plan, page, target.clone());
    Ok(context)
}

/// Returns all render contexts in render order.
///
/// # Arguments
///
/// * `plan` - The render plan containing the derived pages.
///
/// # Returns
///
/// Returns all derived render contexts in the same order as the pages in the plan.
pub fn render_plan_contexts_in_render_order(
    plan: &PageRenderPlanV1,
) -> Vec<super::render_context::PageRenderContextV1> {
    use crate::ui::workspace::page_layout::renderer::render_context::PageRenderContextV1;
    use crate::ui::workspace::page_layout::renderer::render_target::page_render_targets_for_plan;

    let targets = page_render_targets_for_plan(plan);
    let mut contexts = Vec::with_capacity(targets.len());

    for target in targets {
        match render_plan_context_for_target(plan, &target) {
            Ok(context) => contexts.push(context),
            Err(_) => {} // Silently skip errors for this function
        }
    }

    contexts
}

/// Returns a display label for a page when the saved page name is blank.
fn fallback_page_label(report_title: &str, page_index: usize) -> String {
    if report_title.trim().is_empty() {
        format!("Page {}", page_index + 1)
    } else {
        format!("{report_title} - Page {}", page_index + 1)
    }
}

/// Builds one derived widget record from one saved page object.
fn render_widget_from_object(
    object: &PageObjectV1,
    query_results_by_query_name: &HashMap<String, QueryResult>,
) -> PageRenderWidgetV1 {
    let page_count = match &object.kind {
        PageObjectKindV1::QueryTable(table) => query_table_total_page_count(
            &table.table.columns,
            query_results_by_query_name
                .get(&table.query_name)
                .map(|result| result.rows.as_slice())
                .unwrap_or_default(),
            length_to_points(object.top_left_rect().width),
            length_to_points(object.top_left_rect().height),
        ),
        _ => 1,
    };
    PageRenderWidgetV1 {
        object_id: object.id.clone(),
        z_index: object.z_index,
        kind: widget_kind_from_object(object),
        bounds: object.top_left_rect(),
        editable: !object.locked,
        source: object.kind.clone(),
        page_count,
        page_index: 0,
    }
}

/// Converts the stored object kind into a render-plan widget kind.
fn widget_kind_from_object(object: &PageObjectV1) -> PageRenderWidgetKindV1 {
    match &object.kind {
        PageObjectKindV1::TextFrame(_) => PageRenderWidgetKindV1::TextFrame,
        PageObjectKindV1::CurrentDate(_) => PageRenderWidgetKindV1::CurrentDate,
        PageObjectKindV1::Watermark(_) => PageRenderWidgetKindV1::Watermark,
        PageObjectKindV1::Line(_) => PageRenderWidgetKindV1::Line,
        PageObjectKindV1::ImageFrame(_) => PageRenderWidgetKindV1::ImageFrame,
        PageObjectKindV1::QueryTable(_) => PageRenderWidgetKindV1::QueryTable,
    }
}

impl PageRenderWidgetV1 {
    /// Returns the deterministic sort key used to keep rendered widgets stable.
    fn source_order_key(&self) -> (i32, &str) {
        (self.z_index, &self.object_id)
    }
}

#[cfg(test)]
mod tests {
    use super::{derive_page_render_plan, render_plan_pages, render_plan_context_for_target, render_plan_contexts_in_render_order, PageRenderPageRoleV1, PageRenderWidgetKindV1};
    use crate::state::{
        LengthV1, PageDefinitionV1, PageLayoutV1, PageObjectKindV1, PageObjectV1, RectV1,
        ReportAssetsV1, ReportAttachmentsV1, TextFrameObjectV1, TextRunV1,
    };
    use relm4::gtk::{pango, pango::Context};
    use crate::ui::workspace::page_layout::renderer::render_target::PageRenderTargetV1;

    /// Confirms render-plan derivation preserves page order and page IDs.
    #[test]
    fn derive_page_render_plan_preserves_page_order_and_page_ids() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![
            PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string()),
            PageDefinitionV1::new_default("page-2".to_string(), "Page 2".to_string()),
        ];
        let assets = ReportAssetsV1::default();

        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Sample Report",
            &[],
            &layout,
            &assets,
            &attachments,
            None,
            &[],
        )
        .unwrap();

        let pages = render_plan_pages(&plan);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].page_id, "page-1");
        assert_eq!(pages[1].page_id, "page-2");
        assert_eq!(pages[0].role, PageRenderPageRoleV1::Primary);
        assert_eq!(pages[1].role, PageRenderPageRoleV1::Primary);
    }

    /// Confirms widget ordering stays deterministic by render order and ID.
    #[test]
    fn derive_page_render_plan_preserves_object_ids_and_z_order() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        )];

        let mut low = PageObjectV1::new(
            "b".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(10.0),
                LengthV1::points(10.0),
                LengthV1::points(100.0),
                LengthV1::points(30.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "low".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        );
        low.z_index = 1;

        let mut high = PageObjectV1::new(
            "a".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(10.0),
                LengthV1::points(50.0),
                LengthV1::points(100.0),
                LengthV1::points(30.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "high".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        );
        high.z_index = 2;

        let mut same_z = PageObjectV1::new(
            "c".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(10.0),
                LengthV1::points(90.0),
                LengthV1::points(100.0),
                LengthV1::points(30.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                runs: vec![TextRunV1::Literal {
                    value: "same".to_string(),
                }],
                ..TextFrameObjectV1::literal(String::new())
            }),
        );
        same_z.z_index = 2;

        layout.objects = vec![low, high, same_z];
        let assets = ReportAssetsV1::default();

        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Sample Report",
            &[],
            &layout,
            &assets,
            &attachments,
            None,
            &[],
        )
        .unwrap();
        let widgets = &render_plan_pages(&plan)[0].widgets;

        assert_eq!(widgets.len(), 3);
        assert_eq!(widgets[0].object_id, "b");
        assert_eq!(widgets[1].object_id, "a");
        assert_eq!(widgets[2].object_id, "c");
        assert_eq!(widgets[0].kind, PageRenderWidgetKindV1::TextFrame);
        assert_eq!(widgets[1].kind, PageRenderWidgetKindV1::TextFrame);
        assert_eq!(widgets[2].kind, PageRenderWidgetKindV1::TextFrame);
    }

    /// Confirms the render-plan page slice helper returns the same order each time.
    #[test]
    fn render_plan_pages_returns_the_same_page_slice_order_every_time() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        )];
        layout.objects.push(PageObjectV1::new(
            "object-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(50.0),
                LengthV1::points(20.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("table".to_string())),
        ));
        let assets = ReportAssetsV1::default();

        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Sample Report",
            &[],
            &layout,
            &assets,
            &attachments,
            None,
            &[],
        )
        .unwrap();
        let first = render_plan_pages(&plan);
        let second = render_plan_pages(&plan);

        assert_eq!(first.len(), second.len());
        assert_eq!(first[0].page_id, second[0].page_id);
        assert_eq!(first[0].role, second[0].role);
    }

    /// Confirms the preview grid and PDF output use the same derived page order.
    #[test]
    fn preview_grid_uses_the_same_render_plan_page_order_as_pdf_output() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![
            PageDefinitionV1::new_default("page-1".to_string(), "Alpha".to_string()),
            PageDefinitionV1::new_default("page-2".to_string(), "Beta".to_string()),
        ];
        layout.objects.push(PageObjectV1::new(
            "object-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(120.0),
                LengthV1::points(20.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("alpha".to_string())),
        ));
        layout.objects.push(PageObjectV1::new(
            "object-2".to_string(),
            "page-2".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(120.0),
                LengthV1::points(20.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal("beta".to_string())),
        ));
        let assets = ReportAssetsV1::default();

        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Sample Report",
            &[],
            &layout,
            &assets,
            &attachments,
            None,
            &[],
        )
        .unwrap();
        let pango_context = Context::new();
        let pdf_bytes = crate::export::pdf::render_page_render_plan_to_pdf_bytes(&plan, &pango_context).unwrap();
        let pdf_text = String::from_utf8_lossy(&pdf_bytes);
        let first_label_index = pdf_text.find(&plan.pages[0].label).unwrap();
        let second_label_index = pdf_text.find(&plan.pages[1].label).unwrap();

        assert_eq!(render_plan_pages(&plan).len(), 2);
        assert!(first_label_index < second_label_index);
        assert_eq!(plan.pages[0].page_id, "page-1");
        assert_eq!(plan.pages[1].page_id, "page-2");
    }

    #[test]
    fn render_plan_context_for_target_builds_context_for_primary_pages() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![
                super::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: super::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        let target = PageRenderTargetV1::new("page-1", 0, 0);
        let context = render_plan_context_for_target(&plan, &target).unwrap();

        assert_eq!(context.display_label(), "Page 1");
        assert_eq!(context.page_role(), PageRenderPageRoleV1::Primary);
        assert_eq!(context.report_title(), "Test");
    }

    #[test]
    fn render_plan_context_for_target_builds_context_for_continuation_pages() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![
                super::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: super::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                super::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 1,
                    role: super::PageRenderPageRoleV1::Continuation,
                    label: "Page 1 - Continuation 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        let target = PageRenderTargetV1::new("page-1", 1, 1);
        let context = render_plan_context_for_target(&plan, &target).unwrap();

        assert_eq!(context.display_label(), "Page 1 - Continuation 1");
        assert_eq!(context.page_role(), PageRenderPageRoleV1::Continuation);
    }

    #[test]
    fn render_plan_contexts_in_render_order_match_the_derived_page_order() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![
                super::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: super::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
                super::PageRenderPageV1 {
                    page_id: "page-2".to_string(),
                    page_index: 1,
                    role: super::PageRenderPageRoleV1::Primary,
                    label: "Page 2".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        let contexts = render_plan_contexts_in_render_order(&plan);

        assert_eq!(contexts.len(), 2);
        assert_eq!(contexts[0].display_label(), "Page 1");
        assert_eq!(contexts[1].display_label(), "Page 2");
    }

    #[test]
    fn render_plan_context_for_target_rejects_invalid_page_targets() {
        let plan = super::PageRenderPlanV1 {
            report_title: "Test".to_string(),
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            report_file_path: None,
            query_results_by_query_name: Default::default(),
            pages: vec![
                super::PageRenderPageV1 {
                    page_id: "page-1".to_string(),
                    page_index: 0,
                    role: super::PageRenderPageRoleV1::Primary,
                    label: "Page 1".to_string(),
                    page_setup: Default::default(),
                    widgets: vec![],
                },
            ],
        };

        // Invalid page ID
        let target = PageRenderTargetV1::new("page-999", 0, 0);
        let result = render_plan_context_for_target(&plan, &target);
        assert!(result.is_err());

        // Invalid continuation index
        let target = PageRenderTargetV1::new("page-1", 0, 5);
        let result = render_plan_context_for_target(&plan, &target);
        assert!(result.is_err());
    }
}
