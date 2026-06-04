use std::path::{Path, PathBuf};
use std::cell::RefCell;
use std::rc::Rc;

use crate::state::{
    LengthV1, PageDefinitionV1, PageLayoutV1, PageObjectV1, PageOrientationV1, PageSetupV1,
    PaperSizeV1, ReportAttachmentsV1, ReportAssetsV1,
};

/// Stores one page set ready for page-layout browser rendering.
#[derive(Clone, Debug)]
pub(super) struct PageSetSummary {
    /// Zero-based page set index in the current layout.
    pub(super) index: usize,
    /// Stable page definition ID used by page objects.
    pub(super) page_id: String,
    /// User-visible page set name.
    pub(super) name: String,
    /// Query name this generated page set is bound to.
    pub(super) query_name: String,
    /// Page definition used for first-page preview rendering.
    pub(super) page: PageDefinitionV1,
    /// Shared setup for all page sets in this generated layout.
    pub(super) setup: PageSetupV1,
    /// Objects that belong to this page set.
    pub(super) objects: Vec<PageObjectV1>,
    /// Shared embedded image assets used by the page widgets.
    pub(super) assets: Rc<RefCell<ReportAssetsV1>>,
    /// Shared embedded image attachments used by the page widgets.
    pub(super) attachments: Rc<RefCell<ReportAttachmentsV1>>,
    /// Report file path used to resolve relative image links.
    pub(super) report_file_path: Option<PathBuf>,
}

/// Builds generated page-set summaries from the current report query names.
pub(super) fn generated_page_sets_for_queries(
    query_names: &[String],
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> Vec<PageSetSummary> {
    let query_names = if query_names.is_empty() {
        vec![crate::state::ReportDefinition::DEFAULT_QUERY_NAME.to_string()]
    } else {
        query_names.to_vec()
    };
    let layout = generated_page_layout_for_queries(&query_names);

    page_sets_from_layout(&layout, &query_names, assets, attachments, report_file_path)
}

/// Builds page-set summaries from a concrete saved page layout.
pub(super) fn page_sets_from_layout(
    layout: &PageLayoutV1,
    query_names: &[String],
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
            let objects = layout
                .objects
                .iter()
                .filter(|object| object.page_id == page.id)
                .cloned()
                .collect();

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
            }
        })
        .collect()
}

/// Converts one layout length into PDF points for page rendering.
pub(super) fn length_to_points(length: LengthV1) -> f64 {
    crate::state::length_to_points(length)
}

/// Returns the rendered page size in points for one page setup.
pub(super) fn page_size_points(setup: &PageSetupV1, fallback: &PageDefinitionV1) -> (f64, f64) {
    let (mut width, mut height) = match &setup.paper_size {
        PaperSizeV1::Letter => (612.0, 792.0),
        PaperSizeV1::Custom { width, height } => {
            (length_to_points(*width), length_to_points(*height))
        }
    };

    if matches!(setup.orientation, PageOrientationV1::Landscape) && height > width {
        std::mem::swap(&mut width, &mut height);
    }

    if width <= 0.0 || height <= 0.0 {
        return (fallback.width.max(1.0), fallback.height.max(1.0));
    }

    (width, height)
}

/// Returns a compact page setup summary for browser cards and details.
pub(super) fn page_setup_label(setup: &PageSetupV1) -> String {
    let paper = match setup.paper_size {
        PaperSizeV1::Letter => "Letter".to_string(),
        PaperSizeV1::Custom { width, height } => {
            format!(
                "{:.2} x {:.2}",
                length_to_points(width),
                length_to_points(height)
            )
        }
    };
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
    use super::{generated_page_sets_for_queries, length_to_points, page_size_points};
    use crate::state::{
        LengthV1, PageDefinitionV1, PageOrientationV1, PageSetupV1, PaperSizeV1,
        ReportAttachmentsV1, ReportAssetsV1,
    };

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
}
