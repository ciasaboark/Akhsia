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
///
/// The system dialog's page range counts page numbers (grid rows). A row prints every
/// sheet in it, so `begin-print` expands the chosen rows into sheets.
fn configure_print_operation(plan: &Rc<PageRenderPlanV1>, job_name: &str) -> Option<gtk::PrintOperation> {
    let first_page = plan.pages.first()?;
    let rows = plan.row_count();
    let operation = gtk::PrintOperation::new();
    operation.set_job_name(job_name);
    operation.set_n_pages(if rows > 0 { rows as i32 } else { plan.pages.len() as i32 });
    operation.set_unit(gtk::Unit::Points);
    operation.set_use_full_page(true);
    operation.set_embed_page_setup(true);
    operation.set_default_page_setup(Some(&gtk_page_setup(first_page)));

    // Plan page indexes to print, in order; the print job numbers them from zero.
    let sheets: Rc<std::cell::RefCell<Vec<usize>>> =
        Rc::new(std::cell::RefCell::new((0..plan.pages.len()).collect()));
    {
        let plan = plan.clone();
        let sheets = sheets.clone();
        operation.connect_begin_print(move |operation, _| {
            if plan.row_count() == 0 {
                return;
            }
            let settings = operation.print_settings();
            let chosen: Vec<usize> = match &settings {
                Some(settings) if settings.print_pages() == gtk::PrintPages::Ranges => settings
                    .page_ranges()
                    .iter()
                    .flat_map(|range| range.start().max(0) as usize..=range.end().max(0) as usize)
                    .collect(),
                _ => (0..plan.row_count()).collect(),
            };
            let expanded = plan.page_indexes_for_rows(&chosen);
            operation.set_n_pages(expanded.len() as i32);
            *sheets.borrow_mut() = expanded;
            // The rows are already expanded into sheets, so print every sheet of the job.
            if let Some(settings) = settings {
                settings.set_print_pages(gtk::PrintPages::All);
            }
        });
    }
    {
        let plan = plan.clone();
        let sheets = sheets.clone();
        operation.connect_request_page_setup(move |_, _, page_number, setup| {
            let index = sheets.borrow().get(page_number as usize).copied();
            if let Some(page) = index.and_then(|index| plan.pages.get(index)) {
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
            let index = sheets.borrow().get(page_number as usize).copied();
            if let Some(page) = index.and_then(|index| plan.pages.get(index)) {
                draw_page(&context.cairo_context(), &plan, page);
            }
        });
    }
    Some(operation)
}

/// Prints with the newer `GtkPrintDialog` (GTK 4.14+): the dialog only chooses a printer and
/// settings, and the app renders the chosen sheets to PDF itself and writes them to the
/// stream GTK hands back. Page numbers in the dialog's range are grid rows.
fn print_plan_with_print_dialog(parent: &gtk::ApplicationWindow, plan: Rc<PageRenderPlanV1>, job_name: &str) {
    use relm4::gtk::gio;
    let Some(first_page) = plan.pages.first() else {
        show_nothing_to_output(parent);
        return;
    };
    let dialog = gtk::PrintDialog::builder()
        .title(job_name)
        .modal(true)
        .page_setup(&gtk_page_setup(first_page))
        .build();
    let parent = parent.clone();
    let dialog_for_print = dialog.clone();
    dialog.setup(Some(&parent.clone()), gio::Cancellable::NONE, move |result| {
        let setup = match result {
            Ok(setup) => setup,
            // Cancelling the dialog is not an error.
            Err(error) if error.matches(gtk::DialogError::Dismissed) || error.matches(gtk::DialogError::Cancelled) => return,
            Err(error) => {
                show_message(&parent, "Could not print", &error.to_string());
                return;
            }
        };
        let settings = setup.print_settings();
        let rows = plan.row_count();
        let chosen: Vec<usize> = if rows > 0 && settings.print_pages() == gtk::PrintPages::Ranges {
            settings
                .page_ranges()
                .iter()
                .flat_map(|range| range.start().max(0) as usize..=range.end().max(0) as usize)
                .collect()
        } else {
            (0..rows).collect()
        };
        let sheets = if rows > 0 { plan.page_indexes_for_rows(&chosen) } else { (0..plan.pages.len()).collect() };
        let bytes = match crate::ui::workspace::page_layout::renderer::cairo_draw::render_plan_pages_to_pdf(&plan, Some(&sheets)) {
            Ok(bytes) => bytes,
            Err(error) => {
                show_message(&parent, "Could not print", &format!("{error:?}"));
                return;
            }
        };
        let parent_for_stream = parent.clone();
        dialog_for_print.print(Some(&parent), Some(&setup), gio::Cancellable::NONE, move |result| match result {
            Ok(stream) => {
                let written = stream.write_all(&bytes[..], gio::Cancellable::NONE);
                let closed = stream.close(gio::Cancellable::NONE);
                if let Err(error) = written.map(|_| ()).and(closed) {
                    show_message(&parent_for_stream, "Printing failed", &error.to_string());
                }
            }
            Err(error) if error.matches(gtk::DialogError::Dismissed) || error.matches(gtk::DialogError::Cancelled) => {}
            Err(error) => show_message(&parent_for_stream, "Printing failed", &error.to_string()),
        });
    });
}

/// Opens the system print dialog: printers, page range (page numbers), copies, and the
/// printer's own properties where the OS exposes them. Paper size and orientation come from
/// the page layout and are not offered for change.
///
/// Uses `GtkPrintDialog` by default; set `AKHSIA_PRINT_API=operation` to use the older
/// `GtkPrintOperation` path for comparison.
pub(crate) fn print_plan(parent: &gtk::ApplicationWindow, plan: PageRenderPlanV1, job_name: &str) {
    if std::env::var("AKHSIA_PRINT_API").as_deref() != Ok("operation") {
        print_plan_with_print_dialog(parent, Rc::new(plan), job_name);
        return;
    }
    let plan = Rc::new(plan);
    let Some(operation) = configure_print_operation(&plan, job_name) else {
        show_nothing_to_output(parent);
        return;
    };
    let parent_for_errors = parent.clone();
    operation.connect_done(move |_, result| {
        if result == gtk::PrintOperationResult::Error {
            show_message(&parent_for_errors, "Printing failed", "The print job could not be completed.");
        }
    });
    /*
     * `run` spins a nested main loop. Called straight from the app's update (which
     * executes inside a glib future), the first event that wakes another future,
     * such as clicking a dialog tab, panics with EnterError. An idle callback is
     * dispatched outside any future, so the nested loop is safe there.
     */
    let parent = parent.clone();
    gtk::glib::idle_add_local_once(move || {
        if let Err(error) = operation.run(gtk::PrintOperationAction::PrintDialog, Some(&parent)) {
            show_message(&parent, "Could not print", &error.to_string());
        }
    });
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
            let operation = configure_print_operation(&plan, "test").unwrap();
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

        // A page range from the system dialog selects page numbers (rows), zero-based.
        let page_count = |settings: &gtk::PrintSettings| -> Option<usize> {
            let operation = configure_print_operation(&plan, "range").unwrap();
            let path = std::env::temp_dir().join(format!("akhsia-range-{}.pdf", std::process::id()));
            operation.set_export_filename(&path);
            operation.set_print_settings(Some(settings));
            operation.run(gtk::PrintOperationAction::Export, gtk::Window::NONE).ok()?;
            let output = std::process::Command::new("pdfinfo").arg(&path).output().ok()?;
            let _ = std::fs::remove_file(&path);
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .find_map(|line| line.strip_prefix("Pages:"))
                .and_then(|value| value.trim().parse().ok())
        };
        let ranged = gtk::PrintSettings::new();
        ranged.set_print_pages(gtk::PrintPages::Ranges);
        ranged.set_page_ranges(&[gtk::PageRange::new(1, 2)]);
        if let Some(pages) = page_count(&ranged) {
            assert_eq!(pages, 2, "pages 2-3 of 4 should print two sheets");
        }
        if let Some(pages) = page_count(&gtk::PrintSettings::new()) {
            assert_eq!(pages, 4);
        }
    }
}
