//! PDF export and printing for page-layout reports.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{OpenReportState, PageOrientationV1};
use crate::ui::workspace::page_layout::common::page_ranges::parse_page_ranges;
use crate::ui::workspace::page_layout::renderer::cairo_draw::{draw_page, render_plan_pages_to_pdf};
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

/// Shows the PDF export dialog: all pages or a custom selection, then a save location.
pub(crate) fn show_pdf_export_dialog(
    parent: &gtk::ApplicationWindow,
    plan: PageRenderPlanV1,
    suggested_name: &str,
    start_dir: Option<PathBuf>,
) {
    let plan = Rc::new(plan);
    let page_count = plan.pages.len();
    let window = gtk::Window::new();
    window.set_title(Some("Export PDF"));
    window.set_modal(true);
    window.set_transient_for(Some(parent));
    window.set_resizable(false);
    window.set_default_size(440, -1);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(20);
    content.set_margin_end(20);
    content.append(&gtk::Label::builder()
        .label(format!(
            "This report has {page_count} {}.",
            if page_count == 1 { "page" } else { "pages" }
        ))
        .xalign(0.0)
        .build());
    let all_pages = gtk::CheckButton::with_label("All pages");
    all_pages.set_active(true);
    let some_pages = gtk::CheckButton::with_label("Pages:");
    some_pages.set_group(Some(&all_pages));
    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some("e.g. 1, 3, 5-10, 30, 50-99"));
    entry.set_sensitive(false);
    let custom_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    custom_row.append(&some_pages);
    entry.set_hexpand(true);
    custom_row.append(&entry);
    content.append(&all_pages);
    content.append(&custom_row);
    let error_label = gtk::Label::new(None);
    error_label.set_xalign(0.0);
    error_label.add_css_class("error");
    error_label.set_wrap(true);
    content.append(&error_label);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label("Cancel");
    let export = gtk::Button::with_label("Export…");
    export.add_css_class("suggested-action");
    buttons.append(&cancel);
    buttons.append(&export);
    content.append(&buttons);
    window.set_child(Some(&content));

    // Keep Export disabled and show the reason while a custom selection is invalid.
    let revalidate = {
        let entry = entry.clone();
        let error_label = error_label.clone();
        let export = export.clone();
        let some_pages = some_pages.clone();
        Rc::new(move || {
            entry.set_sensitive(some_pages.is_active());
            if !some_pages.is_active() {
                error_label.set_text("");
                export.set_sensitive(true);
                return;
            }
            match parse_page_ranges(&entry.text(), page_count) {
                Ok(pages) => {
                    error_label.remove_css_class("error");
                    error_label.add_css_class("dim-label");
                    error_label.set_text(&format!(
                        "{} {} selected.",
                        pages.len(),
                        if pages.len() == 1 { "page" } else { "pages" }
                    ));
                    export.set_sensitive(true);
                }
                Err(message) => {
                    error_label.remove_css_class("dim-label");
                    error_label.add_css_class("error");
                    error_label.set_text(&message);
                    export.set_sensitive(false);
                }
            }
        })
    };
    {
        let revalidate = revalidate.clone();
        some_pages.connect_toggled(move |_| revalidate());
    }
    {
        let revalidate = revalidate.clone();
        entry.connect_changed(move |_| revalidate());
    }

    {
        let window = window.clone();
        cancel.connect_clicked(move |_| window.close());
    }
    let suggested_name = suggested_name.to_string();
    {
        let window = window.clone();
        let parent = parent.clone();
        export.connect_clicked(move |_| {
            let indexes: Option<Vec<usize>> = if some_pages.is_active() {
                match parse_page_ranges(&entry.text(), page_count) {
                    Ok(pages) => Some(pages),
                    Err(_) => return,
                }
            } else {
                None
            };
            window.close();
            choose_pdf_destination(&parent, plan.clone(), indexes, &suggested_name, start_dir.clone());
        });
    }
    window.present();
}

/// Asks where to save the PDF, then writes it.
fn choose_pdf_destination(
    parent: &gtk::ApplicationWindow,
    plan: Rc<PageRenderPlanV1>,
    indexes: Option<Vec<usize>>,
    suggested_name: &str,
    start_dir: Option<PathBuf>,
) {
    let dialog = gtk::FileChooserDialog::builder()
        .title("Export PDF")
        .transient_for(parent)
        .modal(true)
        .action(gtk::FileChooserAction::Save)
        .build();
    dialog.add_button("Cancel", gtk::ResponseType::Cancel);
    dialog.add_button("Save", gtk::ResponseType::Accept);
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.set_current_name(&format!("{suggested_name}.pdf"));
    if let Some(dir) = start_dir {
        let _ = dialog.set_current_folder(Some(&gtk::gio::File::for_path(dir)));
    }
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("PDF documents"));
    filter.add_pattern("*.pdf");
    dialog.add_filter(&filter);

    let parent = parent.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept
            && let Some(path) = dialog.file().and_then(|file| file.path())
        {
            let path = ensure_pdf_extension(&path);
            match render_plan_pages_to_pdf(&plan, indexes.as_deref())
                .map_err(|error| error.message)
                .and_then(|bytes| std::fs::write(&path, bytes).map_err(|error| error.to_string()))
            {
                Ok(()) => {}
                Err(error) => show_message(&parent, "Could not export the PDF", &error),
            }
        }
        dialog.close();
    });
    dialog.present();
}

/// Adds `.pdf` when the user typed a name without an extension.
fn ensure_pdf_extension(path: &Path) -> PathBuf {
    if path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
    {
        path.to_path_buf()
    } else {
        let mut name = path.as_os_str().to_os_string();
        name.push(".pdf");
        PathBuf::from(name)
    }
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
fn configure_print_operation(plan: &Rc<PageRenderPlanV1>, job_name: &str) -> Option<gtk::PrintOperation> {
    let first_page = plan.pages.first()?;
    let operation = gtk::PrintOperation::new();
    operation.set_job_name(job_name);
    operation.set_n_pages(plan.pages.len() as i32);
    operation.set_unit(gtk::Unit::Points);
    operation.set_use_full_page(true);
    operation.set_embed_page_setup(true);
    operation.set_default_page_setup(Some(&gtk_page_setup(first_page)));
    {
        let plan = plan.clone();
        operation.connect_request_page_setup(move |_, _, page_number, setup| {
            if let Some(page) = plan.pages.get(page_number as usize) {
                let page_setup = gtk_page_setup(page);
                setup.set_paper_size(&page_setup.paper_size());
                setup.set_orientation(page_setup.orientation());
            }
        });
    }
    {
        let plan = plan.clone();
        operation.connect_draw_page(move |_, context, page_number| {
            if let Some(page) = plan.pages.get(page_number as usize) {
                draw_page(&context.cairo_context(), &plan, page);
            }
        });
    }
    Some(operation)
}

/// Opens the system print dialog and prints the selected pages of the plan.
///
/// The dialog lists the system's printers and offers All Pages, Current Page and
/// a Pages range field that accepts selections such as `1, 3, 5-10, 30, 50-99`.
pub(crate) fn print_plan(parent: &gtk::ApplicationWindow, plan: PageRenderPlanV1, job_name: &str) {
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
    if let Err(error) = operation.run(gtk::PrintOperationAction::PrintDialog, Some(parent)) {
        show_message(parent, "Could not print", &error.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::{configure_print_operation, ensure_pdf_extension};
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
    }

    /// Confirms the PDF extension is added only when missing.
    #[test]
    fn pdf_extension_is_added_when_missing() {
        assert_eq!(ensure_pdf_extension(Path::new("/tmp/a")), Path::new("/tmp/a.pdf"));
        assert_eq!(ensure_pdf_extension(Path::new("/tmp/a.PDF")), Path::new("/tmp/a.PDF"));
    }
}
