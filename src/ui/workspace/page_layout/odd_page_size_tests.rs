//! Odd page sizes (very wide, very tall, square, metric) must come out as entered everywhere a page
//! is built: the size calculation the editor and the viewer use, the editor itself, the page
//! bitmaps the thumbnails use, the PDF, and the printed sheet.
//!
//! A custom size is exactly the width and height entered. It has no orientation, so a leftover
//! orientation setting (from a standard size it replaced) must make no difference. Every size is
//! tried with both orientation settings for that reason.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;

use crate::state::{
    InsetsV1, LengthV1, PageDefinitionV1, PageLayoutV1, PageOrientationV1, PageSetupV1, PageUnitSystemV1,
    PaperSizeV1, ReportAssetsV1, ReportAttachmentsV1,
};
use crate::ui::WorkspaceInput;
use crate::ui::workspace::page_layout::common::geometry;
use crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary;
use crate::ui::workspace::page_layout::common::page_templates::{NewPageSetRequestV1, build_new_page_set};
use crate::ui::workspace::page_layout::editor::input::EditorInputProfile;
use crate::ui::workspace::page_layout::editor::{self, EditorBehaviorState, EditorMode};
use crate::ui::workspace::page_layout::renderer::cairo_draw::{render_page_bitmap, render_plan_pages_to_pdf};
use crate::ui::workspace::page_layout::renderer::output::gtk_page_setup;
use crate::ui::workspace::page_layout::renderer::pdf;
use crate::ui::workspace::page_layout::renderer::render_plan::{PageRenderPlanV1, derive_page_render_plan};

/// One odd size: a name for failure messages, the setup, and the page size it must give in points.
struct OddSize {
    name: &'static str,
    setup: PageSetupV1,
    points: (f64, f64),
}

fn custom(width: LengthV1, height: LengthV1, unit_system: PageUnitSystemV1, orientation: PageOrientationV1) -> PageSetupV1 {
    PageSetupV1 {
        paper_size: PaperSizeV1::Custom { width, height },
        unit_system,
        orientation,
        margins: InsetsV1::all(LengthV1::inches(0.25)),
        background_color: None,
    }
}

/// Odd sizes, each once with each orientation setting.
fn odd_sizes() -> Vec<OddSize> {
    let inches = |width: f64, height: f64| (LengthV1::inches(width), LengthV1::inches(height));
    let millimeters = |width: f64, height: f64| (LengthV1::millimeters(width), LengthV1::millimeters(height));
    let mut sizes = Vec::new();
    for orientation in [PageOrientationV1::Portrait, PageOrientationV1::Landscape] {
        let mut add = |name: &'static str, (width, height): (LengthV1, LengthV1), unit_system| {
            let points = (crate::state::length_to_points(width), crate::state::length_to_points(height));
            sizes.push(OddSize { name, setup: custom(width, height, unit_system, orientation), points });
        };
        add("wide (20.1 x 8.5 in)", inches(20.1, 8.5), PageUnitSystemV1::UsCustomary);
        add("tall (3 x 20 in)", inches(3.0, 20.0), PageUnitSystemV1::UsCustomary);
        add("banner (36 x 2 in)", inches(36.0, 2.0), PageUnitSystemV1::UsCustomary);
        add("strip (1.5 x 24 in)", inches(1.5, 24.0), PageUnitSystemV1::UsCustomary);
        add("square (6 x 6 in)", inches(6.0, 6.0), PageUnitSystemV1::UsCustomary);
        add("almost square (4.001 x 4 in)", inches(4.001, 4.0), PageUnitSystemV1::UsCustomary);
        add("metric wide (300 x 100 mm)", millimeters(300.0, 100.0), PageUnitSystemV1::Metric);
        add("metric tall (100 x 300 mm)", millimeters(100.0, 300.0), PageUnitSystemV1::Metric);
    }
    sizes
}

fn close(left: (f64, f64), right: (f64, f64)) -> bool {
    (left.0 - right.0).abs() < 0.01 && (left.1 - right.1).abs() < 0.01
}

/// A render plan for one empty page of this setup, as the viewer, PDF export and printing get it.
fn plan_for(setup: &PageSetupV1) -> PageRenderPlanV1 {
    let mut layout = PageLayoutV1::default();
    layout.page_setup = setup.clone();
    layout.page_definitions = vec![PageDefinitionV1::new_default("page-1".to_string(), "Page 1".to_string())];
    derive_page_render_plan(
        "Odd",
        &[],
        &layout,
        &ReportAssetsV1::default(),
        &ReportAttachmentsV1::default(),
        None,
        &[],
    )
    .expect("a plan")
}

/// The page size calculation the editor, the viewer and its previews use.
#[test]
fn the_editor_and_viewer_size_calculation_gives_the_entered_size() {
    for odd in odd_sizes() {
        let size = geometry::page_size_points(&odd.setup, &PageDefinitionV1::default());
        assert!(close(size, odd.points), "{} ({:?}): {size:?}", odd.name, odd.setup.orientation);
    }
}

/// The page size calculation PDF export, page bitmaps and printing use.
#[test]
fn the_pdf_size_calculation_gives_the_entered_size() {
    for odd in odd_sizes() {
        let size = pdf::page_size_points(&odd.setup);
        assert!(close(size, odd.points), "{} ({:?}): {size:?}", odd.name, odd.setup.orientation);
    }
}

/// The page the editor draws on, in a report's editor and in a template's.
#[gtk::test]
fn the_editor_works_on_a_page_of_the_entered_size() {
    for mode in [EditorMode::Report, EditorMode::Template] {
        for odd in odd_sizes() {
            let page_set = page_set_for(&odd.setup);
            assert!(close((page_set.page.width, page_set.page.height), odd.points), "{} page set", odd.name);
            let (sender, _receiver) = relm4::channel::<WorkspaceInput>();
            let (_widget, handle) = editor::build(
                page_set,
                0,
                "Odd",
                Rc::new(RefCell::new(EditorBehaviorState::default())),
                EditorInputProfile::default(),
                mode,
                sender,
                |_, _| {},
            );
            let (setup, size) = handle.page_setup();
            assert_eq!(setup, odd.setup, "{} keeps its setup", odd.name);
            assert!(close(size, odd.points), "{} in {mode:?}: {size:?}", odd.name);
        }
    }
}

/// Changing a page to an odd size in the editor, and undoing and redoing that.
#[gtk::test]
fn the_editor_keeps_an_odd_size_through_changing_undoing_and_redoing() {
    let letter = PageSetupV1::default_letter_portrait();
    let (sender, _receiver) = relm4::channel::<WorkspaceInput>();
    let (_widget, handle) = editor::build(
        page_set_for(&letter),
        0,
        "Odd",
        Rc::new(RefCell::new(EditorBehaviorState::default())),
        EditorInputProfile::default(),
        EditorMode::Template,
        sender,
        |_, _| {},
    );
    for odd in odd_sizes() {
        handle.set_page_setup(odd.setup.clone(), odd.points);
        assert!(close(handle.page_setup().1, odd.points), "{} after the change", odd.name);
        assert!(handle.undo().is_some());
        assert!(close(handle.page_setup().1, (612.0, 792.0)), "{} undone", odd.name);
        assert!(handle.redo().is_some());
        assert!(close(handle.page_setup().1, odd.points), "{} redone", odd.name);
        // Back to the start for the next size.
        handle.set_page_setup(letter.clone(), (612.0, 792.0));
    }
}

/// The page bitmaps (thumbnails, previews) have the shape of the page.
#[test]
fn page_bitmaps_have_the_shape_of_the_entered_size() {
    for odd in odd_sizes() {
        let bitmap = render_page_bitmap(&plan_for(&odd.setup), 0, 400.0).expect("a bitmap");
        assert_eq!(bitmap.width, 400, "{}", odd.name);
        let expected_height = (400.0 * odd.points.1 / odd.points.0).round().max(1.0);
        assert!((f64::from(bitmap.height) - expected_height).abs() <= 1.0, "{}: {} px high", odd.name, bitmap.height);
    }
}

/// The page size written into the PDF, read from the page's media box.
fn pdf_media_box(bytes: &[u8]) -> (f64, f64) {
    let text = String::from_utf8_lossy(bytes);
    let after = text.split("/MediaBox").nth(1).expect("a media box");
    let numbers: Vec<f64> = after
        .trim_start()
        .trim_start_matches('[')
        .split(']')
        .next()
        .expect("the box")
        .split_whitespace()
        .map(|number| number.parse().expect("a number"))
        .collect();
    (numbers[2] - numbers[0], numbers[3] - numbers[1])
}

#[test]
fn the_pdf_page_is_the_entered_size() {
    for odd in odd_sizes() {
        let bytes = render_plan_pages_to_pdf(&plan_for(&odd.setup), None).expect("a PDF");
        let size = pdf_media_box(&bytes);
        assert!(close(size, odd.points), "{} ({:?}): {size:?}", odd.name, odd.setup.orientation);
    }
}

/// The printed sheet: the area a page is printed on is the page's size, whatever the sheet is
/// called and however the printer turns it.
#[gtk::test]
fn the_printed_page_is_the_entered_size() {
    for odd in odd_sizes() {
        let plan = plan_for(&odd.setup);
        let setup = gtk_page_setup(&plan.pages[0]);
        let printed = (setup.page_width(gtk::Unit::Points), setup.page_height(gtk::Unit::Points));
        assert!(close(printed, odd.points), "{} ({:?}): {printed:?}", odd.name, odd.setup.orientation);
    }
}

fn page_set_for(setup: &PageSetupV1) -> PageSetSummary {
    build_new_page_set(
        NewPageSetRequestV1 {
            index: 0,
            name: "Odd".to_string(),
            setup: setup.clone(),
            with_template_content: false,
            query_name: String::new(),
            query_uuid: uuid::Uuid::nil(),
            query_result: None,
            assets: &ReportAssetsV1::default(),
            attachments: &ReportAttachmentsV1::default(),
            report_file_path: None,
        },
        &[],
    )
}
