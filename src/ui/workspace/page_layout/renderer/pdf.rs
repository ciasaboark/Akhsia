use crate::state::{PageOrientationV1, PageSetupV1, PaperSizeV1, length_to_points};
use crate::ui::workspace::page_layout::renderer::render_plan::PageRenderPlanV1;
use relm4::gtk::pango;

/// Human-readable error returned when PDF export cannot be assembled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PdfExportError {
    /// Human-readable failure message.
    pub(crate) message: String,
}

/// Converts one derived page render plan into a printable PDF byte stream.
pub(crate) fn render_page_render_plan_to_pdf_bytes(
    plan: &PageRenderPlanV1,
    _pango_context: &pango::Context,
) -> Result<Vec<u8>, PdfExportError> {
    crate::ui::workspace::page_layout::renderer::cairo_draw::render_plan_pages_to_pdf(plan, None)
}

/// Returns the page size in PDF points for one page setup.
pub(crate) fn page_size_points(setup: &PageSetupV1) -> (f64, f64) {
    let (mut width, mut height) =
        setup
            .paper_size
            .points()
            .unwrap_or_else(|| match &setup.paper_size {
                PaperSizeV1::Custom { width, height } => {
                    (length_to_points(*width), length_to_points(*height))
                }
                _ => (612.0, 792.0),
            });

    // A custom size is exactly the width and height that were set.
    let is_custom = matches!(setup.paper_size, PaperSizeV1::Custom { .. });
    if matches!(setup.orientation, PageOrientationV1::Landscape) && height > width && !is_custom {
        std::mem::swap(&mut width, &mut height);
    }

    (width, height)
}

/// Returns the current generated date string used for PDF-only report rendering.
pub(crate) fn current_generated_date_text() -> String {
    crate::formatting::current_date_text(None)
}

/// Formats the current date with an optional saved format string.
pub(crate) fn current_date_text(format: &Option<String>) -> String {
    crate::formatting::current_date_text(format.as_deref())
}
