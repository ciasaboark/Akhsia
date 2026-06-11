use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::state::{
    PageDefinitionV1, PageLayoutV1, PageOrientationV1, PageSetupV1, PaperSizeV1, QueryResult,
    ReportAssetsV1, ReportAttachmentsV1,
};
use crate::ui::workspace::page_layout::common::runtime::PageLayoutQueryRuntime;

pub(crate) use crate::ui::workspace::page_layout::common::geometry::{
    length_to_points, page_size_points,
};

/// Stores one page set ready for page-layout browser rendering.
#[derive(Clone, Debug)]
pub(crate) struct PageSetSummary {
    /// Zero-based page set index in the current layout.
    pub(crate) index: usize,
    /// Stable page definition ID used by page objects.
    pub(crate) page_id: String,
    /// User-visible page set name.
    pub(crate) name: String,
    /// Query name this generated page set is bound to.
    pub(crate) query_name: String,
    /// Page definition used for first-page preview rendering.
    pub(crate) page: PageDefinitionV1,
    /// Shared setup for all page sets in this generated layout.
    pub(crate) setup: PageSetupV1,
    /// Objects that belong to this page set.
    pub(crate) objects: Vec<crate::state::PageObjectV1>,
    /// Shared embedded image assets used by the page widgets.
    pub(crate) assets: Rc<RefCell<ReportAssetsV1>>,
    /// Shared embedded image attachments used by the page widgets.
    pub(crate) attachments: Rc<RefCell<ReportAttachmentsV1>>,
    /// Report file path used to resolve relative image links.
    pub(crate) report_file_path: Option<PathBuf>,
    /// Live query result column names for the page set's bound query.
    pub(crate) query_result_column_names: Vec<String>,
    /// Live query result column names keyed by report query name.
    pub(crate) query_result_column_names_by_query_name:
        std::collections::HashMap<String, Vec<String>>,
    /// Live query result rows for the page set's bound query, if available.
    pub(crate) query_result: Option<QueryResult>,
    /// Total number of pages in this page set (derived from render plan).
    pub(crate) page_count: usize,
}

/// Builds generated page-set summaries from the current report query names.
pub(crate) fn generated_page_sets_for_queries(
    query_names: &[String],
    query_results: &[Option<&QueryResult>],
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> Vec<PageSetSummary> {
    let query_names = if query_names.is_empty() {
        vec![crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string()]
    } else {
        query_names.to_vec()
    };
    let runtime = PageLayoutQueryRuntime::from_query_results(&query_names, query_results);
    let layout = generated_page_layout_for_queries(&query_names);

    page_sets_from_layout(
        &layout,
        &query_names,
        &runtime,
        assets,
        attachments,
        report_file_path,
    )
}

/// Builds page-set summaries from a concrete saved page layout.
pub(crate) fn page_sets_from_layout(
    layout: &PageLayoutV1,
    query_names: &[String],
    runtime: &PageLayoutQueryRuntime,
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> Vec<PageSetSummary> {
    let query_names = if query_names.is_empty() {
        vec![crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string()]
    } else {
        query_names.to_vec()
    };

    let shared_assets = Rc::new(RefCell::new(assets.clone()));
    let shared_attachments = Rc::new(RefCell::new(attachments.clone()));

    layout
        .page_definitions
        .iter()
        .enumerate()
        .map(|(index, page)| {
            let query_name = query_names
                .get(index)
                .cloned()
                .unwrap_or_else(|| crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string());
            let query_result_column_names = runtime
                .query_result_column_names_by_query_name
                .get(&query_name)
                .cloned()
                .unwrap_or_default();
            let objects = runtime.reconcile_query_table_objects(
                layout
                    .objects
                    .iter()
                    .filter(|object| object.page_id == page.id)
                    .cloned()
                    .collect(),
                &query_result_column_names,
            );
            let query_result = runtime
                .query_results_by_query_name
                .get(&query_name)
                .cloned();
            let page_count = compute_page_count_for_page_set(
                page,
                &query_name,
                &layout.page_setup,
                &objects,
                assets,
                attachments,
                report_file_path,
            );

            PageSetSummary {
                index,
                page_id: page.id.clone(),
                name: page.name.clone(),
                query_name,
                page: page.clone(),
                setup: layout.page_setup.clone(),
                objects,
                assets: shared_assets.clone(),
                attachments: shared_attachments.clone(),
                report_file_path: report_file_path.map(PathBuf::from),
                query_result_column_names,
                query_result_column_names_by_query_name: runtime
                    .query_result_column_names_by_query_name
                    .clone(),
                query_result,
                page_count,
            }
        })
        .collect()
}

fn compute_page_count_for_page_set(
    page: &PageDefinitionV1,
    query_name: &str,
    setup: &PageSetupV1,
    objects: &[crate::state::PageObjectV1],
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> usize {
    let layout = PageLayoutV1 {
        page_setup: setup.clone(),
        page_definitions: vec![page.clone()],
        objects: objects.to_vec(),
        ..PageLayoutV1::default()
    };
    let plan = crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan(
        "",
        &[query_name.to_string()],
        &layout,
        assets,
        attachments,
        report_file_path,
        &[None],
    );
    match plan {
        Ok(plan) => {
            let pages =
                crate::ui::workspace::page_layout::renderer::render_plan::render_plan_pages(&plan);
            pages.len().max(1)
        }
        Err(_) => 1,
    }
}

/// Returns a compact page setup summary for browser cards and details.
pub(crate) fn page_setup_label(setup: &PageSetupV1) -> String {
    let paper = setup.paper_size.label();
    let orientation = match setup.orientation {
        PageOrientationV1::Portrait => "Portrait",
        PageOrientationV1::Landscape => "Landscape",
    };

    format!("{paper} {orientation}")
}

/// Builds a generated default page layout with one page set per query name.
fn generated_page_layout_for_queries(query_names: &[String]) -> PageLayoutV1 {
    let mut layout = PageLayoutV1::default();
    layout.page_setup = PageSetupV1::default_letter_portrait();

    for (index, query_name) in query_names.iter().enumerate() {
        let page_number = index + 1;
        let page_id = format!("page-{page_number}");
        let page_name = if query_name.trim().is_empty() {
            format!("Page Set {page_number}")
        } else {
            query_name.clone()
        };
        let mut query_layout =
            crate::state::default_page_report::build_default_page_layout_for_query(
                query_name.clone(),
            );

        layout
            .page_definitions
            .push(PageDefinitionV1::new_default(page_id.clone(), page_name));

        for object in &mut query_layout.objects {
            object.page_id = page_id.clone();
            object.id = format!("{}-{page_number}", object.id);
        }
        layout.objects.extend(query_layout.objects);
    }

    layout
}

#[cfg(test)]
mod tests {
    use super::{
        generated_page_sets_for_queries, length_to_points, page_sets_from_layout, page_size_points,
    };
    use crate::state::{
        LengthV1, PageObjectKindV1, PageObjectV1, PageOrientationV1, PageSetupV1, PaperSizeV1,
        QueryResult, QueryTableColumnV1, QueryTableFrameObjectV1, QueryTableObjectV1, RectV1,
        ReportAssetsV1, ReportAttachmentsV1, ResultColumn,
    };
    use crate::state::{PageDefinitionV1, PageLayoutV1};
    use crate::ui::workspace::page_layout::common::runtime::PageLayoutQueryRuntime;

    /// Checks the unit conversion used by page rendering dimensions.
    #[test]
    fn length_to_points_converts_inches_and_preserves_points() {
        /*
         * The GTK renderer treats PDF points as its page-space unit. Inch
         * values from custom paper sizes and margins must convert before the
         * renderer applies zoom.
         */
        assert_eq!(length_to_points(LengthV1::points(72.0)), 72.0);
        assert_eq!(length_to_points(LengthV1::inches(1.0)), 72.0);
        assert!((length_to_points(LengthV1::millimeters(25.4)) - 72.0).abs() < f64::EPSILON);
    }

    /// Checks default and custom page setup dimensions used by previews.
    #[test]
    fn page_size_points_uses_letter_orientation_and_custom_lengths() {
        let fallback = PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string());
        let portrait = PageSetupV1::default_letter_portrait();
        assert_eq!(page_size_points(&portrait, &fallback), (612.0, 792.0));

        let mut landscape = PageSetupV1::default_letter_portrait();
        landscape.orientation = PageOrientationV1::Landscape;
        assert_eq!(page_size_points(&landscape, &fallback), (792.0, 612.0));

        let custom = PageSetupV1 {
            paper_size: PaperSizeV1::Custom {
                width: LengthV1::inches(4.0),
                height: LengthV1::inches(6.0),
            },
            ..PageSetupV1::default_letter_portrait()
        };
        assert_eq!(page_size_points(&custom, &fallback), (288.0, 432.0));
    }

    /// Checks that generated browser data creates one page set per query.
    #[test]
    fn generated_page_sets_for_queries_creates_one_page_set_per_query() {
        /*
         * The initial page-layout UI upgrades table reports visually by giving
         * every query its own page set. This keeps page-set browsing meaningful
         * before full editable page-layout persistence is wired into runtime
         * state.
         */
        let assets = ReportAssetsV1::default();
        let attachments = ReportAttachmentsV1::default();
        let page_sets = generated_page_sets_for_queries(
            &["sales".to_string(), "inventory".to_string()],
            &[None, None],
            &assets,
            &attachments,
            None,
        );

        assert_eq!(page_sets.len(), 2);
        assert_eq!(page_sets[0].page_id, "page-1");
        assert_eq!(page_sets[0].query_name, "sales");
        assert_eq!(page_sets[1].page_id, "page-2");
        assert_eq!(page_sets[1].query_name, "inventory");
        assert!(
            page_sets[0]
                .objects
                .iter()
                .all(|object| object.page_id == "page-1"),
            "The first generated page set should only contain objects assigned to its page."
        );
        assert!(
            page_sets[1]
                .objects
                .iter()
                .all(|object| object.page_id == "page-2"),
            "The second generated page set should only contain objects assigned to its page."
        );
    }

    /// Confirms page-set building appends live query columns to saved tables.
    #[test]
    fn page_sets_from_layout_reconciles_query_table_columns_against_live_results() {
        /*
         * Saved query tables need to keep their existing user edits while still
         * adopting newly returned result columns. This test exercises the
         * layout adapter because it is the point where the editor and sidebar
         * get their concrete page-object copies.
         */
        let mut layout = PageLayoutV1::default();
        layout.page_definitions.push(PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        ));
        layout.objects.push(PageObjectV1::new(
            "query-table".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(200.0),
                LengthV1::points(120.0),
            ),
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                query_name: "Query 1".to_string(),
                table: {
                    let mut table = QueryTableObjectV1::new();
                    table.columns.push(QueryTableColumnV1::field(
                        "source:stable-1".to_string(),
                        "first".to_string(),
                        "First".to_string(),
                    ));
                    table
                },
            }),
        ));

        let query_result = QueryResult {
            columns: vec![
                ResultColumn {
                    name: "first".to_string(),
                },
                ResultColumn {
                    name: "second".to_string(),
                },
            ],
            rows: Vec::new(),
            row_count: 0,
        };
        let runtime = PageLayoutQueryRuntime::from_query_results(
            &["Query 1".to_string()],
            &[Some(&query_result)],
        );
        let page_sets = page_sets_from_layout(
            &layout,
            &["Query 1".to_string()],
            &runtime,
            &ReportAssetsV1::default(),
            &ReportAttachmentsV1::default(),
            None,
        );

        let PageObjectKindV1::QueryTable(query_table) = &page_sets[0].objects[0].kind else {
            panic!("Expected the test page to contain a query-table widget.");
        };

        assert_eq!(
            query_table
                .table
                .columns
                .iter()
                .map(|column| column.label.clone())
                .collect::<Vec<_>>(),
            vec!["First".to_string(), "second".to_string()]
        );
        assert_eq!(query_table.table.columns.len(), 2);
    }
}
