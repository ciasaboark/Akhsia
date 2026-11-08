//! PDF export and printing for page-layout reports.

use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{OpenReportState, PageOrientationV1};
use crate::ui::workspace::page_layout::renderer::cairo_draw::draw_page;
use crate::ui::workspace::page_layout::renderer::pdf::page_size_points;
use crate::ui::workspace::page_layout::renderer::render_plan::{
    PageRenderPageV1, PageRenderPlanV1, derive_page_render_plan,
};

/// Builds the render plan for every page set of an open report, using its fetched data.
pub(crate) fn plan_for_report(report: &OpenReportState) -> Option<PageRenderPlanV1> {
    let layout = report.report.page_layout.clone()?;
    if layout.page_definitions.is_empty() {
        return None;
    }
    let query_names: Vec<String> = report
        .report
        .queries
        .iter()
        .map(|query| query.name.clone())
        .collect();
    let results: Vec<Option<std::sync::Arc<crate::state::QueryResult>>> = (0..query_names.len())
        .map(|index| {
            report
                .query_states
                .get(index)
                .and_then(|state| state.current_result.clone())
        })
        .collect();
    let result_refs: Vec<Option<&crate::state::QueryResult>> =
        results.iter().map(|result| result.as_deref()).collect();
    derive_page_render_plan(
        report.title(),
        &query_names,
        &layout,
        &report.report.assets,
        &report.report.attachments,
        report.file_path.as_deref(),
        &result_refs,
    )
    .ok()
}

/// Tells the user why an output action could not start.
fn show_message(parent: &gtk::ApplicationWindow, message: &str, detail: &str) {
    #[allow(deprecated)]
    let dialog = gtk::MessageDialog::builder()
        .transient_for(parent)
        .modal(true)
        .message_type(gtk::MessageType::Error)
        .buttons(gtk::ButtonsType::Close)
        .text(message)
        .secondary_text(detail)
        .build();
    dialog.connect_response(|dialog, _| dialog.close());
    dialog.present();
}

/// Explains that there is nothing to output yet.
pub(crate) fn show_nothing_to_output(parent: &gtk::ApplicationWindow) {
    show_message(
        parent,
        "No pages to output",
        "Add a page set in the page layout view and fetch the report's data first.",
    );
}

/// Builds the GTK page setup for one page of the plan.
fn gtk_page_setup(page: &PageRenderPageV1) -> gtk::PageSetup {
    let (width, height) = page_size_points(&page.page_setup);
    let setup = gtk::PageSetup::new();
    let (short, long) = if width <= height {
        (width, height)
    } else {
        (height, width)
    };
    setup.set_paper_size(&gtk::PaperSize::new_custom(
        "page",
        "Page",
        short,
        long,
        gtk::Unit::Points,
    ));
    setup.set_orientation(if matches!(page.page_setup.orientation, PageOrientationV1::Landscape)
        || width > height
    {
        gtk::PageOrientation::Landscape
    } else {
        gtk::PageOrientation::Portrait
    });
    for set_margin in [
        gtk::PageSetup::set_top_margin,
        gtk::PageSetup::set_bottom_margin,
        gtk::PageSetup::set_left_margin,
        gtk::PageSetup::set_right_margin,
    ] {
        set_margin(&setup, 0.0, gtk::Unit::Points);
    }
    setup
}

/// Builds a print operation that draws the plan's pages with the shared renderer.
fn configure_print_operation(
    plan: &Rc<PageRenderPlanV1>,
    job_name: &str,
    sheets: Option<Vec<usize>>,
) -> Option<gtk::PrintOperation> {
    // Plan page indexes to print, in order; the print job numbers them from zero.
    let sheets: Rc<Vec<usize>> = Rc::new(sheets.unwrap_or_else(|| (0..plan.pages.len()).collect()));
    let first_page = plan.pages.get(*sheets.first()?)?;
    let operation = gtk::PrintOperation::new();
    operation.set_job_name(job_name);
    operation.set_n_pages(sheets.len() as i32);
    operation.set_unit(gtk::Unit::Points);
    operation.set_use_full_page(true);
    operation.set_embed_page_setup(true);
    operation.set_default_page_setup(Some(&gtk_page_setup(first_page)));
    {
        let plan = plan.clone();
        let sheets = sheets.clone();
        operation.connect_request_page_setup(move |_, _, page_number, setup| {
            if let Some(page) = sheets.get(page_number as usize).and_then(|index| plan.pages.get(*index)) {
                let page_setup = gtk_page_setup(page);
                setup.set_paper_size(&page_setup.paper_size());
                setup.set_orientation(page_setup.orientation());
            }
        });
    }
    {
        let plan = plan.clone();
        let sheets = sheets.clone();
        operation.connect_draw_page(move |_, context, page_number| {
            if let Some(page) = sheets.get(page_number as usize).and_then(|index| plan.pages.get(*index)) {
                draw_page(&context.cairo_context(), &plan, page);
            }
        });
    }
    Some(operation)
}

/// Asks which pages to print, then opens the system print dialog for them.
///
/// Page numbers are grid rows: choosing `3` prints every sheet in row 3 (3A, 3B, ...).
/// The system dialog lists the printers and its own page range applies to the chosen sheets.
pub(crate) fn print_plan(parent: &gtk::ApplicationWindow, plan: PageRenderPlanV1, job_name: &str) {
    use crate::ui::blueprint::export_dialog::pdf_export_config_panel::AkhPdfExportConfigPanel;
    let plan = Rc::new(plan);
    if plan.pages.is_empty() {
        show_nothing_to_output(parent);
        return;
    }
    let window = gtk::Window::new();
    window.set_title(Some("Print Pages"));
    window.set_modal(true);
    window.set_transient_for(Some(parent));
    window.set_resizable(false);
    window.set_default_size(460, -1);
    let panel = AkhPdfExportConfigPanel::new();
    panel.set_page_count(Some(plan.row_count()));
    panel.set_sheet_count(plan.pages.len());
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(20);
    content.set_margin_end(20);
    content.append(panel.widget());
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label("Cancel");
    let next = gtk::Button::with_label("Print…");
    next.add_css_class("suggested-action");
    buttons.append(&cancel);
    buttons.append(&next);
    content.append(&buttons);
    window.set_child(Some(&content));
    {
        let next_for_validity = next.clone();
        panel.connect_validity_changed(move |valid| next_for_validity.set_sensitive(valid));
        next.set_sensitive(panel.is_valid());
    }
    {
        let window = window.clone();
        cancel.connect_clicked(move |_| window.close());
    }
    {
        let window = window.clone();
        let parent = parent.clone();
        let job_name = job_name.to_string();
        let panel = panel.clone();
        next.connect_clicked(move |_| {
            let sheets = panel.selected_pages().map(|rows| plan.page_indexes_for_rows(&rows));
            window.close();
            let Some(operation) = configure_print_operation(&plan, &job_name, sheets) else {
                show_nothing_to_output(&parent);
                return;
            };
            let parent_for_errors = parent.clone();
            operation.connect_done(move |_, result| {
                if result == gtk::PrintOperationResult::Error {
                    show_message(&parent_for_errors, "Printing failed", "The print job could not be completed.");
                }
            });
            if let Err(error) = operation.run(gtk::PrintOperationAction::PrintDialog, Some(&parent)) {
                show_message(&parent, "Could not print", &error.to_string());
            }
        });
    }
    window.present();
}

#[cfg(test)]
mod tests {
    use super::configure_print_operation;
    use crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan;
    use std::path::Path;
    use std::rc::Rc;

    /// Prints a four-page plan to a PDF file through GTK's print pipeline.
    ///
    /// This covers the same drawing and page-size handling as the print dialog,
    /// without needing a printer or desktop portal. Page ranges are applied by
    /// GTK's dialog and are not exercised by file export.
    #[test]
    #[ignore = "GTK must run on one thread: cargo test print_operation -- --ignored --test-threads=1"]
    fn print_operation_writes_a_pdf_through_the_shared_renderer() {
        use relm4::gtk;
        use relm4::gtk::prelude::*;
        use crate::state::{LengthV1, PageDefinitionV1, PageLayoutV1};
        let _ = gtk::init();
        let layout = PageLayoutV1 {
            page_definitions: (1..=4)
                .map(|n| PageDefinitionV1::new_default(format!("page-{n}"), format!("Page {n}")))
                .collect(),
            ..PageLayoutV1::default()
        };
        let _ = LengthV1::points(1.0);
        let plan = Rc::new(
            derive_page_render_plan(
                "Print Test",
                &[],
                &layout,
                &Default::default(),
                &Default::default(),
                None,
                &[],
            )
            .unwrap(),
        );
        assert_eq!(plan.pages.len(), 4);
        // GTK writes compressed PDFs, so compare sizes instead of counting pages.
        let export = |name: &str, settings: &gtk::PrintSettings| -> usize {
            let operation = configure_print_operation(&plan, "test", None).unwrap();
            let path = std::env::temp_dir().join(format!("akhsia-{name}-{}.pdf", std::process::id()));
            operation.set_export_filename(&path);
            operation.set_print_settings(Some(settings));
            let result = operation.run(gtk::PrintOperationAction::Export, gtk::Window::NONE);
            assert!(result.is_ok(), "{result:?}");
            let bytes = std::fs::read(&path).unwrap_or_default();
            let _ = std::fs::remove_file(&path);
            assert!(bytes.starts_with(b"%PDF"));
            bytes.len()
        };
        let settings = gtk::PrintSettings::new();
        let size = export("all", &settings);
        assert!(size > 500, "the exported PDF looks empty ({size} bytes)");
    }
}
