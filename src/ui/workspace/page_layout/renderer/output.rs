//! PDF export and printing for page-layout reports.

use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;
use adw::prelude::*;

use crate::state::{OpenReportState, PageSetupV1};
use crate::ui::workspace::page_layout::renderer::cairo_draw::draw_page;
use crate::ui::workspace::page_layout::renderer::pdf::page_size_points;
use crate::ui::workspace::page_layout::renderer::render_plan::{
    PageRenderPageV1, PageRenderPlanV1, derive_page_render_plan,
};

/// Builds the render plan for every page set of an open report, using its fetched data.
pub(crate) fn plan_for_report(state: &crate::state::AppState, report: &OpenReportState) -> Option<PageRenderPlanV1> {
    let mut layout = report.report.page_layout.clone()?;
    if layout.page_definitions.is_empty() {
        return None;
    }
    // Database name widgets show the connection each query uses.
    let labels: std::collections::HashMap<String, String> = report
        .report
        .queries
        .iter()
        .zip(state.database_labels(report))
        .filter_map(|(query, label)| label.map(|label| (query.query_uuid.to_string(), label)))
        .collect();
    for object in &mut layout.objects {
        object.resolve_database_label(&labels);
    }
    let query_names: Vec<String> = report
        .report
        .queries
        .iter()
        .map(|query| query.query_uuid.to_string())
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
    .map(|mut plan| {
        plan.document_info = super::render_plan::PdfDocumentInfo {
            author: report.report.author.clone(),
            subject: report.report.description.clone(),
        };
        plan
    })
}

/// Tells the user why an output action could not start.
fn show_message(parent: &gtk::ApplicationWindow, message: &str, detail: &str) {
    build_print_message(parent.upcast_ref(), message, detail).present();
}

/// Builds a standard text-only alert window. Close handles both Enter and Escape; technical
/// details remain plain text so messages containing markup characters are displayed literally.
#[allow(deprecated)] // Keep standalone windows rather than adaptive dialog overlays.
fn build_print_message(parent: &gtk::Window, message: &str, detail: &str) -> adw::MessageDialog {
    let dialog = adw::MessageDialog::new(Some(parent), Some(message), Some(detail));
    dialog.set_modal(true);
    dialog.add_responses(&[("close", "Close")]);
    dialog.set_default_response(Some("close"));
    dialog.set_close_response("close");
    dialog
}

/// Explains that there is nothing to output yet.
pub(crate) fn show_nothing_to_output(parent: &gtk::ApplicationWindow) {
    show_message(
        parent,
        "No pages to output",
        "Add a page set in the page layout view and fetch the report's data first.",
    );
}

/// The paper to print a page on, as its short and long side in points, and the orientation to
/// print it in.
///
/// The paper is exactly the size of the page, whatever way it is set up. GTK describes a sheet by
/// its short and long side and turns it with the orientation, so the page is printed on its side
/// when it is wider than tall, and upright otherwise. The orientation stored in the page setup is
/// not consulted: the page's own shape already says which way it goes.
fn paper_and_orientation(setup: &PageSetupV1) -> ((f64, f64), gtk::PageOrientation) {
    let (width, height) = page_size_points(setup);
    let paper = if width <= height { (width, height) } else { (height, width) };
    let orientation = if width > height { gtk::PageOrientation::Landscape } else { gtk::PageOrientation::Portrait };
    (paper, orientation)
}

/// Builds the GTK page setup for one page of the plan.
pub(crate) fn gtk_page_setup(page: &PageRenderPageV1) -> gtk::PageSetup {
    let ((short, long), orientation) = paper_and_orientation(&page.page_setup);
    let setup = gtk::PageSetup::new();
    setup.set_paper_size(&gtk::PaperSize::new_custom(
        "page",
        "Page",
        short,
        long,
        gtk::Unit::Points,
    ));
    setup.set_orientation(orientation);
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

/// Returns the page numbers a system print dialog range selects.
///
/// The dialog only knows the pages the user already chose, so its range counts those pages
/// (zero-based) rather than the report's page numbers.
fn rows_for_dialog_range(chosen_rows: &[usize], ranges: &[(i32, i32)]) -> Vec<usize> {
    ranges
        .iter()
        .flat_map(|(start, end)| (*start.max(&0) as usize)..=(*end.max(&0) as usize))
        .filter_map(|position| chosen_rows.get(position).copied())
        .collect()
}

/// Returns the page numbers (zero-based) a print job covers after the dialog's own range.
fn rows_to_print(chosen_rows: &[usize], settings: Option<&gtk::PrintSettings>) -> Vec<usize> {
    match settings {
        Some(settings) if settings.print_pages() == gtk::PrintPages::Ranges => {
            let ranges: Vec<(i32, i32)> = settings
                .page_ranges()
                .iter()
                .map(|range| (range.start(), range.end()))
                .collect();
            rows_for_dialog_range(chosen_rows, &ranges)
        }
        _ => chosen_rows.to_vec(),
    }
}

/// Builds a print operation that draws the plan's pages with the shared renderer.
///
/// `chosen_rows` are the page numbers (grid rows) picked before the dialog opened. The system
/// dialog's page range counts those pages. A row prints every sheet in it, so `begin-print`
/// expands the chosen rows into sheets.
fn configure_print_operation(
    plan: &Rc<PageRenderPlanV1>,
    chosen_rows: Rc<Vec<usize>>,
    job_name: &str,
) -> Option<gtk::PrintOperation> {
    let first_page = plan.pages.first()?;
    let rows = plan.row_count();
    let operation = gtk::PrintOperation::new();
    operation.set_job_name(job_name);
    operation.set_n_pages(if rows > 0 { chosen_rows.len() as i32 } else { plan.pages.len() as i32 });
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
            let chosen = rows_to_print(&chosen_rows, settings.as_ref());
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
fn print_plan_with_print_dialog(
    parent: &gtk::ApplicationWindow,
    plan: Rc<PageRenderPlanV1>,
    chosen_rows: Rc<Vec<usize>>,
    job_name: &str,
) {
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
    // The pages chosen before this dialog are drawn on worker threads while the user picks a printer. The dialog's own
    // range is only known when Print is pressed, and is applied to the finished document then and not before: a page
    // taken out earlier could only be had back by drawing it again.
    let chosen_sheets: Vec<usize> = if plan.row_count() > 0 {
        plan.page_indexes_for_rows(&chosen_rows)
    } else {
        (0..plan.pages.len()).collect()
    };
    let render = super::print_render::PrintRender::start(&plan, chosen_sheets);
    dialog.setup(Some(&parent.clone()), gio::Cancellable::NONE, move |result| {
        let setup = match result {
            Ok(setup) => setup,
            // Closing the setup dialog (Esc, Cancel, the close button) reports an error whose
            // kind differs between platforms, and nothing was printed yet, so stay silent.
            Err(error) => {
                if !error.matches(gtk::DialogError::Dismissed)
                    && !error.matches(gtk::DialogError::Cancelled)
                {
                    show_message(&parent, "Could not print", &error.to_string());
                }
                return;
            }
        };
        let settings = setup.print_settings();
        let wanted: Vec<usize> = if plan.row_count() > 0 {
            plan.page_indexes_for_rows(&rows_to_print(&chosen_rows, Some(&settings)))
        } else {
            (0..plan.pages.len()).collect()
        };
        // Where in the finished document the wanted pages are.
        let keep: Vec<usize> = render
            .sheets()
            .iter()
            .enumerate()
            .filter(|(_, sheet)| wanted.contains(sheet))
            .map(|(position, _)| position)
            .collect();
        let print = {
            let (parent, dialog_for_print, setup) = (parent.clone(), dialog_for_print.clone(), setup.clone());
            move |document: Result<std::rc::Rc<Vec<u8>>, String>| {
                let bytes = match document.and_then(|all| {
                    super::pdf_parallel::keep_pages(&all, &keep).map_err(|error| error.message)
                }) {
                    Ok(bytes) => bytes,
                    Err(message) => {
                        show_message(&parent, "Could not print", &message);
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
                    // The same applies to cancelling while the job is being handed over.
                    Err(error) => {
                        if !error.matches(gtk::DialogError::Dismissed)
                            && !error.matches(gtk::DialogError::Cancelled)
                        {
                            show_message(&parent_for_stream, "Could not print", &error.to_string());
                        }
                    }
                });
            }
        };
        if render.is_ready() {
            render.when_ready(print);
        } else {
            // Still being drawn: say so, if it takes more than a moment.
            let waiting = super::print_render::PrintWaitDialog::start(&parent, &render);
            render.when_ready(move |document| {
                // Giving up from the window means nothing is printed, whenever the pages come.
                let gave_up = waiting.was_cancelled();
                waiting.close();
                if !gave_up {
                    print(document);
                }
            });
        }
    });
}

/// Asks which page sets and pages to print, then opens the system print dialog.
///
/// The system dialog offers printers, copies and the printer's own properties where the OS
/// exposes them; its page range cannot be hidden, so it applies to the pages chosen here.
/// Paper size and orientation come from the page layout and are not offered for change.
pub(crate) fn print_plan(parent: &gtk::ApplicationWindow, plan: PageRenderPlanV1, job_name: &str) {
    let plan = Rc::new(plan);
    if plan.row_count() == 0 {
        // Plans without page numbers have nothing to choose between.
        start_print(parent, plan, Rc::new(Vec::new()), job_name);
        return;
    }
    let parent_for_print = parent.clone();
    let job_name = job_name.to_string();
    let for_selection = plan.clone();
    super::page_selection::show_print_selection_dialog(parent, plan.clone(), move |selection| {
        let rows = match selection {
            super::page_selection::Selection::Everything => (0..for_selection.row_count()).collect(),
            super::page_selection::Selection::Rows(rows) => rows,
        };
        start_print(&parent_for_print, for_selection.clone(), Rc::new(rows), &job_name);
    });
}

/// Opens the system print dialog for the already chosen page numbers.
///
/// Uses `GtkPrintDialog` by default; set `AKHSIA_PRINT_API=operation` to use the older
/// `GtkPrintOperation` path for comparison.
fn start_print(parent: &gtk::ApplicationWindow, plan: Rc<PageRenderPlanV1>, chosen_rows: Rc<Vec<usize>>, job_name: &str) {
    // GtkPrintDialog only exists where GIO's Unix support does (Linux, macOS); on Windows GTK
    // answers "not supported on this platform". GtkPrintOperation drives the native Windows
    // print dialog, so Windows always takes that path.
    if !cfg!(windows) && std::env::var("AKHSIA_PRINT_API").as_deref() != Ok("operation") {
        print_plan_with_print_dialog(parent, plan, chosen_rows, job_name);
        return;
    }
    let Some(operation) = configure_print_operation(&plan, chosen_rows, job_name) else {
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
    use relm4::gtk;

    /// The paper is as large as the page and is turned only when the page is wider than tall,
    /// whatever orientation the page setup holds.
    #[test]
    fn printing_uses_the_size_of_the_page_and_turns_it_only_when_it_is_wider_than_tall() {
        use crate::state::{LengthV1, PageOrientationV1, PageSetupV1, PaperSizeV1};
        let custom = |width: f64, height: f64, orientation| PageSetupV1 {
            paper_size: PaperSizeV1::Custom { width: LengthV1::inches(width), height: LengthV1::inches(height) },
            orientation,
            ..PageSetupV1::default()
        };
        for orientation in [PageOrientationV1::Portrait, PageOrientationV1::Landscape] {
            // 3 in wide by 20 in tall is printed upright on a sheet of that size.
            let (paper, turned) = super::paper_and_orientation(&custom(3.0, 20.0, orientation));
            assert_eq!(paper, (216.0, 1440.0));
            assert_eq!(turned, gtk::PageOrientation::Portrait);
            // 20 in wide by 3 in tall is the same sheet, turned.
            let (paper, turned) = super::paper_and_orientation(&custom(20.0, 3.0, orientation));
            assert_eq!(paper, (216.0, 1440.0));
            assert_eq!(turned, gtk::PageOrientation::Landscape);
        }
        // A standard size is turned by its orientation, as before.
        let mut letter = PageSetupV1::default();
        letter.paper_size = PaperSizeV1::Letter;
        assert_eq!(super::paper_and_orientation(&letter).1, gtk::PageOrientation::Portrait);
        letter.orientation = PageOrientationV1::Landscape;
        let (paper, turned) = super::paper_and_orientation(&letter);
        assert_eq!(paper, (612.0, 792.0));
        assert_eq!(turned, gtk::PageOrientation::Landscape);
    }
    /// All print messages share one neutral Close action. Verify safe keyboard defaults and
    /// literal diagnostics, since these windows may contain raw renderer or printing errors.
    #[gtk::test]
    #[allow(deprecated)]
    fn print_messages_use_standard_alert_with_one_close_response() {
        use adw::prelude::*;
        use relm4::gtk::prelude::*;
        /// Finds the actual response button so the test exercises its dismissal behavior,
        /// rather than just emitting the response signal without GTK's button handling.
        fn close_button(widget: &gtk::Widget) -> Option<gtk::Button> {
            if let Some(button) = widget.downcast_ref::<gtk::Button>()
                && button.label().as_deref() == Some("Close")
            {
                return Some(button.clone());
            }
            let mut child = widget.first_child();
            while let Some(current) = child {
                if let Some(button) = close_button(&current) {
                    return Some(button);
                }
                child = current.next_sibling();
            }
            None
        }
        adw::init().expect("libadwaita initializes");
        let parent = gtk::Window::new();
        for heading in ["No pages to output", "Could not print", "Printing failed"] {
            let dialog = super::build_print_message(&parent, heading, "Error: <printer> & output");
            assert_eq!(dialog.heading().as_deref(), Some(heading));
            assert_eq!(dialog.body(), "Error: <printer> & output");
            assert!(!dialog.is_body_use_markup());
            assert_eq!(dialog.default_response().as_deref(), Some("close"));
            assert_eq!(dialog.close_response(), "close");
            assert_eq!(dialog.response_label("close"), "Close");
            assert_eq!(dialog.response_appearance("close"), adw::ResponseAppearance::Default);
            assert!(!dialog.has_response("cancel") && !dialog.has_response("retry"));
            dialog.present();
            assert!(dialog.is_modal());
            assert_eq!(dialog.transient_for().as_ref(), Some(&parent));
            close_button(dialog.upcast_ref()).expect("the Close button exists").emit_clicked();
            assert!(!dialog.is_visible());
        }
    }
    use super::{configure_print_operation, rows_for_dialog_range};
    use crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan;
    use std::path::Path;
    use std::rc::Rc;

    #[test]
    fn the_dialog_range_counts_the_pages_already_chosen() {
        let chosen = [0, 2, 4, 5, 8];
        assert_eq!(rows_for_dialog_range(&chosen, &[(0, 1)]), vec![0, 2]);
        assert_eq!(rows_for_dialog_range(&chosen, &[(1, 1), (3, 4)]), vec![2, 5, 8]);
        // Positions past the chosen pages select nothing.
        assert_eq!(rows_for_dialog_range(&chosen, &[(4, 9)]), vec![8]);
    }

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
            let operation = configure_print_operation(&plan, Rc::new((0..plan.row_count()).collect()), "test").unwrap();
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
            let operation = configure_print_operation(&plan, Rc::new((0..plan.row_count()).collect()), "range").unwrap();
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
