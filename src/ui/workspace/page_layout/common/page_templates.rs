//! Pre-defined page-set templates offered to new users.

use std::path::PathBuf;

use uuid::Uuid;

use crate::state::template::AktFileV1;

use crate::state::{
    InsetsV1, LengthV1, PageObjectKindV1, PageObjectV1, PageOrientationV1, PageSetupV1,
    PageUnitSystemV1, PaperSizeV1, QueryResult, RectV1, ReportAssetsV1, ReportAttachmentsV1,
    TextAlignmentV1, TextFrameObjectV1, TextRunV1, TextStyleV1,
};
use crate::ui::workspace::page_layout::common::layout_adapter::{
    DefaultQueryPageSetSpecV1, PageSetSummary, build_default_page_set_for_query,
    page_size_points, recompute_page_count_for_page_set,
};

/// Margin of the US size templates: one inch.
const US_TEMPLATE_MARGIN_POINTS: f64 = 72.0;
/// Margin of the A4 template: 2.5 centimeters.
const A4_TEMPLATE_MARGIN_POINTS: f64 = 2.5 / 2.54 * 72.0;

/// Font size of the report title in every template.
const TEMPLATE_TITLE_FONT_POINTS: f64 = 16.0;

/// A ready-made page layout the user can start from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PageTemplateV1 {
    /// US Letter, portrait.
    LetterPortrait,
    /// 11 x 17 inch tabloid, landscape.
    TabloidLandscape,
    /// A4, portrait.
    A4Portrait,
}

impl PageTemplateV1 {
    /// Every template in the order it is offered.
    pub(crate) const ALL: [PageTemplateV1; 3] = [
        PageTemplateV1::LetterPortrait,
        PageTemplateV1::TabloidLandscape,
        PageTemplateV1::A4Portrait,
    ];

    /// Short title shown on the template card.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::LetterPortrait => "US Letter, portrait",
            Self::TabloidLandscape => "11 x 17, landscape",
            Self::A4Portrait => "A4, portrait",
        }
    }

    /// One-line description shown under the title.
    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::LetterPortrait => "8.5 x 11 in. Title, data table and page numbers.",
            Self::TabloidLandscape => "17 x 11 in. A wide page for tables with many columns.",
            Self::A4Portrait => "210 x 297 mm. Title, data table and page numbers.",
        }
    }

    /// Margin on every side of the page, in points.
    pub(crate) fn margin_points(self) -> f64 {
        match self {
            Self::LetterPortrait | Self::TabloidLandscape => US_TEMPLATE_MARGIN_POINTS,
            Self::A4Portrait => A4_TEMPLATE_MARGIN_POINTS,
        }
    }

    /// Page setup used by this template.
    pub(crate) fn setup(self) -> PageSetupV1 {
        let (paper_size, orientation, unit_system) = match self {
            Self::LetterPortrait => (
                PaperSizeV1::Letter,
                PageOrientationV1::Portrait,
                PageUnitSystemV1::UsCustomary,
            ),
            Self::TabloidLandscape => (
                PaperSizeV1::Tabloid,
                PageOrientationV1::Landscape,
                PageUnitSystemV1::UsCustomary,
            ),
            Self::A4Portrait => (
                PaperSizeV1::A4,
                PageOrientationV1::Portrait,
                PageUnitSystemV1::Metric,
            ),
        };
        PageSetupV1 {
            paper_size,
            unit_system,
            orientation,
            margins: InsetsV1::all(LengthV1::points(self.margin_points())),
            background_color: None,
        }
    }
}

/// Everything needed to create a new page set.
pub(crate) struct NewPageSetRequestV1<'a> {
    /// Zero-based index of the new page set.
    pub(crate) index: usize,
    /// Display name of the page set.
    pub(crate) name: String,
    /// Page setup for the new page set.
    pub(crate) setup: PageSetupV1,
    /// Whether to fill the page with the template's title, table and page numbers.
    pub(crate) with_template_content: bool,
    /// Query the page set renders.
    pub(crate) query_name: String,
    /// UUID of that query.
    pub(crate) query_uuid: Uuid,
    /// Most recent result of that query, if it has run.
    pub(crate) query_result: Option<QueryResult>,
    /// Report assets.
    pub(crate) assets: &'a ReportAssetsV1,
    /// Report attachments.
    pub(crate) attachments: &'a ReportAttachmentsV1,
    /// Report file path for relative image links.
    pub(crate) report_file_path: Option<PathBuf>,
}

/// Returns an ID not used by any existing page set.
fn next_page_id(existing: &[PageSetSummary]) -> (usize, String) {
    let mut number = existing.len() + 1;
    loop {
        let id = format!("page-{number}");
        if !existing.iter().any(|page_set| page_set.page_id == id) {
            return (number - 1, id);
        }
        number += 1;
    }
}

/// Builds a new page set, laying the template content out for the page size.
pub(crate) fn build_new_page_set(
    request: NewPageSetRequestV1<'_>,
    existing: &[PageSetSummary],
) -> PageSetSummary {
    let (unique_index, page_id) = next_page_id(existing);
    let spec = DefaultQueryPageSetSpecV1 {
        query_name: request.query_name.clone(),
        query_uuid: request.query_uuid,
        query_result: request.query_result.clone(),
        page_set_index: unique_index,
        report_file_path: request.report_file_path.clone(),
    };
    let mut page_set = build_default_page_set_for_query(&spec, request.assets, request.attachments);
    page_set.index = request.index;
    page_set.page_id = page_id.clone();
    page_set.name = request.name.clone();
    page_set.page.id = page_id.clone();
    page_set.page.name = request.name;
    page_set.setup = request.setup;
    let (page_width, page_height) = page_size_points(&page_set.setup, &page_set.page);
    page_set.page.width = page_width;
    page_set.page.height = page_height;

    if request.with_template_content {
        layout_template_objects(&mut page_set, page_width, page_height);
    } else {
        page_set.objects.clear();
    }
    for object in &mut page_set.objects {
        object.page_id = page_id.clone();
    }
    recompute_page_count_for_page_set(&mut page_set);
    page_set
}

/// A name for a new page set: `base` when no page set has it, otherwise `base` with the lowest
/// number from 2 up that makes it unique ("Sales", "Sales 2", "Sales 3"). Names are compared
/// without regard to case.
pub(crate) fn unique_page_set_name(base: &str, existing: &[PageSetSummary]) -> String {
    let base = base.trim();
    let taken = |name: &str| existing.iter().any(|page_set| page_set.name.trim().eq_ignore_ascii_case(name));
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|number| format!("{base} {number}"))
        .find(|candidate| !taken(candidate))
        .expect("an unused number exists")
}

/// Builds a new page set from a user's template.
///
/// The page set takes the template's page setup and widgets, with fresh ids so they cannot clash
/// with those of other page sets. Database names are linked to the page set's query; query tables
/// are left unbound for the caller to link, as it does for the built-in templates. The template's
/// images are added to the page set's attachments.
pub(crate) fn build_page_set_from_template(
    request: NewPageSetRequestV1<'_>,
    template: &AktFileV1,
    existing: &[PageSetSummary],
) -> PageSetSummary {
    let query_uuid = request.query_uuid;
    let mut page_set = build_new_page_set(NewPageSetRequestV1 { with_template_content: false, ..request }, existing);
    let layout = &template.page_layout;
    let Some(definition) = layout.page_definitions.first() else {
        return page_set;
    };

    page_set.setup = definition.setup.clone().unwrap_or_else(|| layout.page_setup.clone());
    let mut page = definition.clone();
    page.id = page_set.page_id.clone();
    page.name = page_set.name.clone();
    page.query_id = None;
    let (page_width, page_height) = page_size_points(&page_set.setup, &page);
    page.width = page_width;
    page.height = page_height;
    page_set.page = page;

    page_set.objects = layout
        .objects
        .iter()
        .filter(|object| object.page_id == definition.id)
        .map(|object| {
            let mut object = object.clone();
            object.id = format!("{}-{}", object.id, page_set.page_id);
            object.page_id = page_set.page_id.clone();
            if let PageObjectKindV1::TextFrame(frame) = &mut object.kind {
                for run in &mut frame.runs {
                    if let TextRunV1::DatabaseName { query_id, .. } = run {
                        if !query_uuid.is_nil() {
                            *query_id = query_uuid.to_string();
                        }
                    }
                }
            }
            object
        })
        .collect();

    {
        let mut attachments = page_set.attachments.borrow_mut();
        for (hash, attachment) in &template.attachments.attachments {
            attachments.attachments.entry(hash.clone()).or_insert_with(|| attachment.clone());
        }
    }
    recompute_page_count_for_page_set(&mut page_set);
    page_set
}

/// Positions the default objects inside the page margins and adds a page-number footer.
///
/// The title, date, divider and table are laid out from the top margin downward, and the page
/// number footer sits on the bottom margin, so nothing reaches into the margins.
fn layout_template_objects(page_set: &mut PageSetSummary, page_width: f64, page_height: f64) {
    let margins = &page_set.setup.margins;
    let (left, right, top, bottom) = (
        crate::state::length_to_points(margins.left),
        crate::state::length_to_points(margins.right),
        crate::state::length_to_points(margins.top),
        crate::state::length_to_points(margins.bottom),
    );
    let content_width = (page_width - left - right).max(72.0);
    let footer_height = 18.0;
    // Offsets below the top margin: the title, the rule under it, and the table under that.
    let title_top = top;
    let divider_top = top + 48.0;
    let table_top = top + 60.0;
    let footer_top = page_height - bottom - footer_height;
    let table_height = (footer_top - 6.0 - table_top).max(72.0);
    let pt = LengthV1::points;

    let mut objects = Vec::new();
    for object in std::mem::take(&mut page_set.objects) {
        let rect = if object.id.starts_with("report-title") {
            RectV1::new(pt(left), pt(title_top), pt(content_width * 0.66), pt(36.0))
        } else if object.id.starts_with("generated-date") {
            RectV1::new(
                pt(left + content_width * 0.66),
                pt(title_top),
                pt(content_width * 0.34),
                pt(24.0),
            )
        } else if object.id.starts_with("header-divider") {
            RectV1::new(pt(left), pt(divider_top), pt(content_width), pt(1.0))
        } else if object.id.starts_with("query-table") {
            RectV1::new(pt(left), pt(table_top), pt(content_width), pt(table_height))
        } else {
            objects.push(object);
            continue;
        };
        let mut kind = object.kind.clone();
        // The template's title is the report title widget, at 16 pt, instead of fixed text.
        if object.id.starts_with("report-title") {
            kind = PageObjectKindV1::TextFrame(TextFrameObjectV1 {
                style: TextStyleV1 { font_size: pt(TEMPLATE_TITLE_FONT_POINTS), ..TextFrameObjectV1::report_title_widget().style },
                ..TextFrameObjectV1::report_title_widget()
            });
        }
        if let PageObjectKindV1::Line(line) = &mut kind {
            line.start.x = pt(left);
            line.end.x = pt(left + content_width);
            // A divider is a horizontal rule, so both ends sit at the rule's height.
            line.start.y = pt(divider_top);
            line.end.y = pt(divider_top);
        }
        let mut moved = PageObjectV1::new(object.id.clone(), object.page_id.clone(), rect, kind);
        moved.z_index = object.z_index;
        moved.visible = object.visible;
        moved.locked = object.locked;
        objects.push(moved);
    }

    let footer = TextFrameObjectV1 {
        style: TextStyleV1 {
            font_size: pt(10.0),
            alignment: TextAlignmentV1::Center,
            ..TextStyleV1::default()
        },
        ..TextFrameObjectV1::page_number("Page ", "", crate::state::PageNumberFormatV1::PlainNumbers)
    };
    let mut footer_object = PageObjectV1::new(
        format!("page-number-{}", page_set.page_id),
        page_set.page_id.clone(),
        RectV1::new(pt(left), pt(footer_top), pt(content_width), pt(footer_height)),
        PageObjectKindV1::TextFrame(footer),
    );
    footer_object.z_index = 5;
    objects.push(footer_object);
    page_set.objects = objects;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_set_names_get_a_number_only_when_taken() {
        let mut taken = Vec::new();
        for expected in ["Sales", "Sales 2", "sales 3"] {
            let name = unique_page_set_name(if expected == "sales 3" { "sales" } else { "Sales" }, &taken);
            assert_eq!(name, expected);
            let mut page_set = build_new_page_set(
                NewPageSetRequestV1 {
                    index: taken.len(),
                    name: name.clone(),
                    setup: PageTemplateV1::LetterPortrait.setup(),
                    with_template_content: false,
                    query_name: String::new(),
                    query_uuid: Uuid::nil(),
                    query_result: None,
                    assets: &ReportAssetsV1::default(),
                    attachments: &ReportAttachmentsV1::default(),
                    report_file_path: None,
                },
                &taken,
            );
            page_set.name = name;
            taken.push(page_set);
        }
    }

    /// Confirms every template has a distinct label and a non-empty description.
    #[test]
    fn templates_have_unique_labels() {
        let mut labels: Vec<&str> = PageTemplateV1::ALL.iter().map(|t| t.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), PageTemplateV1::ALL.len());
        assert!(PageTemplateV1::ALL.iter().all(|t| !t.description().is_empty()));
    }

    /// Confirms a template page set carries a title, table and page number footer within the page.
    #[test]
    fn template_page_set_contains_title_table_and_page_numbers() {
        for template in PageTemplateV1::ALL {
            let page_set = build_new_page_set(
                NewPageSetRequestV1 {
                    index: 0,
                    name: "Sales".to_string(),
                    setup: template.setup(),
                    with_template_content: true,
                    query_name: "Query 1".to_string(),
                    query_uuid: Uuid::nil(),
                    query_result: None,
                    assets: &ReportAssetsV1::default(),
                    attachments: &ReportAttachmentsV1::default(),
                    report_file_path: None,
                },
                &[],
            );
            let kinds: Vec<&PageObjectKindV1> =
                page_set.objects.iter().map(|object| &object.kind).collect();
            assert!(kinds.iter().any(|k| matches!(k, PageObjectKindV1::QueryTable(_))));
            assert!(kinds.iter().any(|k| matches!(k, PageObjectKindV1::TextFrame(_))));
            // The title is the report title widget at 16 pt, not fixed text.
            let title = page_set
                .objects
                .iter()
                .find_map(|object| match &object.kind {
                    PageObjectKindV1::TextFrame(frame) if frame.is_report_title() => Some(frame),
                    _ => None,
                })
                .expect("the template has a report title widget");
            assert_eq!(title.style.font_size.value, 16.0);
            assert!(title.style.bold);
            assert!(
                !kinds.iter().any(|k| matches!(k, PageObjectKindV1::TextFrame(frame)
                    if matches!(frame.runs.as_slice(), [TextRunV1::Literal { .. }]))),
                "no fixed-text title is left"
            );
            let (width, height) = page_size_points(&page_set.setup, &page_set.page);
            let margin = template.margin_points();
            for object in &page_set.objects {
                let rect = object.top_left_rect();
                let right = crate::state::length_to_points(rect.x)
                    + crate::state::length_to_points(rect.width);
                let bottom = crate::state::length_to_points(rect.y)
                    + crate::state::length_to_points(rect.height);
                assert!(right <= width - margin + 0.5, "{} reaches into the right margin", object.id);
                assert!(bottom <= height - margin + 0.5, "{} reaches into the bottom margin", object.id);
                assert!(crate::state::length_to_points(rect.x) >= margin - 0.5, "{} reaches into the left margin", object.id);
                assert!(crate::state::length_to_points(rect.y) >= margin - 0.5, "{} reaches into the top margin", object.id);
            }
        }
    }

    /// Confirms the margins are one inch for the US templates and 2.5 centimeters for A4.
    #[test]
    fn template_margins_follow_the_paper_standard() {
        assert_eq!(PageTemplateV1::LetterPortrait.margin_points(), 72.0);
        assert_eq!(PageTemplateV1::TabloidLandscape.margin_points(), 72.0);
        assert!((PageTemplateV1::A4Portrait.margin_points() - 70.866).abs() < 0.01);
        let margins = PageTemplateV1::A4Portrait.setup().margins;
        assert!((crate::state::length_to_points(margins.left) - 70.866).abs() < 0.01);
    }
}
