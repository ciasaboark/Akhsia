
use relm4::gtk;
use relm4::gtk::pango;
use relm4::gtk::prelude::*;

use super::WorkspaceInput;
use super::common::ReportViewCapabilities;
use crate::app_settings::{
    NullDisplayMode, TableMinimapMode, TableTextStylePreference,
};
use crate::state::{QueryResult, ReportSelection, ResultCell};

mod canvas_view;
mod grid;
mod minimap;
mod query_tabs;

pub(crate) use canvas_view::{begin_report, build_toolbar, copy_selection, freeze_header, pinch_anchor, set_alternate_rows, set_freeze_header, set_show_row_numbers, show_row_numbers, zoom_with_wheel};
pub(crate) use query_tabs::build_query_tab_bar;

/// Capability declaration owned by the digital-first table layout.
pub(crate) const CAPABILITIES: ReportViewCapabilities = ReportViewCapabilities {
    supports_copy: true,
    supports_copy_with_formatting: true,
    supports_zoom: true,
    supports_selection: true,
    supports_select_all: true,
    supports_minimap: true,
    ..ReportViewCapabilities::NONE
};

/// Number of leading rows that should always be considered for column sizing.
/// How long a copy may run before the progress popup appears, in milliseconds.
pub(crate) const COPY_PROGRESS_DELAY_MS: u64 = 500;
/// TEMPORARY, for testing the copy progress popup: each slice of a copy handles this many rows,
/// then waits this long. Remove both, and the throttling in `copy_selection`, once testing is done (the copy then
/// goes back to an idle callback that works in slices of a few milliseconds).
pub(crate) const COPY_TEST_ROWS_PER_SLICE: usize = 500;
pub(crate) const COPY_TEST_SLICE_PAUSE_MS: u64 = 60;
const COLUMN_WIDTH_LEADING_ROW_SAMPLE: usize = 250;
/// Fraction of the remaining rows to sample for approximate column sizing.
const COLUMN_WIDTH_REMAINING_ROW_SAMPLE_PERCENT: usize = 5;
/// Extra pixel padding added to sampled text widths for cell chrome and spacing.
const COLUMN_WIDTH_PADDING_PX: i32 = 24;
/// Minimum width kept for very short columns so headers and cells stay readable.
const COLUMN_MIN_WIDTH_PX: i32 = 72;
/// Lowest font point size accepted for a custom table text style.
const TABLE_STYLE_MIN_FONT_SIZE_PT: f64 = 1.0;
/// Highest font point size accepted for a custom table text style.
const TABLE_STYLE_MAX_FONT_SIZE_PT: f64 = 256.0;

/// Builds the table view for one structured query result.
pub(super) fn build_result_widget(
    query_result: &QueryResult,
    null_display: NullDisplayMode,
    header_style: &TableTextStylePreference,
    body_style: &TableTextStylePreference,
    show_minimap: bool,
    minimap_mode: TableMinimapMode,
    minimap_show_diff: bool,
    minimap_diff_sensitivity: f64,
    selected_elements: &[ReportSelection],
    input_sender: relm4::Sender<WorkspaceInput>,
) -> gtk::Widget {
    canvas_view::build(
        query_result, null_display, header_style, body_style, show_minimap, minimap_mode,
        minimap_show_diff, minimap_diff_sensitivity, selected_elements, input_sender,
    )
}

/// Returns the text one table cell should display for the current null preference.
fn table_cell_display_text(cell: &ResultCell, null_display: NullDisplayMode) -> String {
    match (&cell.text, null_display) {
        (Some(value), _) => value.clone(),
        (None, NullDisplayMode::LiteralNull) => String::from("NULL"),
        (None, NullDisplayMode::Blank) => String::new(),
    }
}

/// Measures approximate per-column widths from headers and sampled row content.
fn measure_sampled_column_widths(
    scroller: &gtk::ScrolledWindow,
    query_result: &QueryResult,
    zoom_percent: f64,
    null_display: NullDisplayMode,
    body_style: &TableTextStylePreference,
) -> Vec<i32> {
    let pango_context = scroller.create_pango_context();
    let layout = gtk::pango::Layout::new(&pango_context);
    if let Some(font_description) = measurement_font_description(body_style, zoom_percent) {
        layout.set_font_description(Some(&font_description));
    }
    let sampled_row_indices = sampled_row_indices(query_result.rows.len());
    let mut widths = Vec::with_capacity(query_result.columns.len());

    for (column_index, column) in query_result.columns.iter().enumerate() {
        /*
         * The table should prefer a horizontal scrollbar over squeezing text
         * into unreadable columns, so we size each column from representative
         * content before handing the view to GTK.
         */
        let mut max_width = measure_text_width(&layout, &column.name, zoom_percent, body_style);

        for &row_index in &sampled_row_indices {
            if let Some(value) = query_result.rows[row_index].values.get(column_index) {
                max_width = max_width.max(measure_text_width(
                    &layout,
                    &table_cell_display_text(value, null_display),
                    zoom_percent,
                    body_style,
                ));
            }
        }

        let scaled_padding = scale_table_dimension(COLUMN_WIDTH_PADDING_PX, zoom_percent);
        let scaled_min_width = scale_table_dimension(COLUMN_MIN_WIDTH_PX, zoom_percent);
        widths.push((max_width + scaled_padding).max(scaled_min_width));
    }

    widths
}

/// Returns the row indices used to approximate digital-first column widths.
pub(crate) fn sampled_row_indices(total_rows: usize) -> Vec<usize> {
    let leading_rows = total_rows.min(COLUMN_WIDTH_LEADING_ROW_SAMPLE);
    let mut indices: Vec<usize> = (0..leading_rows).collect();

    for row_index in leading_rows..total_rows {
        if should_sample_remaining_row(row_index) {
            indices.push(row_index);
        }
    }

    indices
}

/// Returns whether one post-leading row should participate in width sampling.
fn should_sample_remaining_row(row_index: usize) -> bool {
    /*
     * Use a deterministic multiplicative hash so the sample stays stable
     * across redraws without pulling in a random-number dependency.
     */
    row_index.wrapping_mul(1_103_515_245).wrapping_add(12_345) % 100
        < COLUMN_WIDTH_REMAINING_ROW_SAMPLE_PERCENT
}

/// Measures one string with the same font configuration used by table cells.
fn measure_text_width(
    layout: &gtk::pango::Layout,
    text: &str,
    zoom_percent: f64,
    body_style: &TableTextStylePreference,
) -> i32 {
    layout.set_text(text);
    let (width, _) = layout.pixel_size();
    if body_style.enabled && body_style.style.size_pt.is_some() {
        width
    } else {
        scale_table_dimension(width, zoom_percent)
    }
}

/// Builds the Pango font description used for column width measurement.
fn measurement_font_description(
    body_style: &TableTextStylePreference,
    zoom_percent: f64,
) -> Option<pango::FontDescription> {
    if !body_style.enabled {
        return None;
    }

    let style = &body_style.style;
    if style
        .font_family
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .is_empty()
        && style.size_pt.is_none()
        && !style.bold
        && !style.italic
    {
        return None;
    }

    let mut description = pango::FontDescription::new();
    if let Some(font_family) = style.font_family.as_deref().map(str::trim)
        && !font_family.is_empty()
    {
        description.set_family(font_family);
    }
    if let Some(size_pt) = style.size_pt.filter(|value| value.is_finite()) {
        let scaled_size = scaled_table_font_size_pt(size_pt, zoom_percent);
        description.set_size((scaled_size * f64::from(pango::SCALE)).round() as i32);
    }
    if style.bold {
        description.set_weight(pango::Weight::Bold);
    }
    if style.italic {
        description.set_style(pango::Style::Italic);
    }

    Some(description)
}

/// Scales one table dimension using the current unsaved runtime zoom level.
fn scale_table_dimension(value: i32, zoom_percent: f64) -> i32 {
    /*
     * We keep column sizing tied to the same zoom used by GTK CSS so larger
     * text receives wider fixed columns instead of being clipped immediately.
     */
    ((value as f64) * normalized_table_zoom_scale(zoom_percent)).ceil() as i32
}

/// Applies runtime zoom to one configured table font size and clamps bad values.
fn scaled_table_font_size_pt(size_pt: f64, zoom_percent: f64) -> f64 {
    (size_pt * normalized_table_zoom_scale(zoom_percent))
        .clamp(TABLE_STYLE_MIN_FONT_SIZE_PT, TABLE_STYLE_MAX_FONT_SIZE_PT)
}

/// Converts a user-entered percentage into a bounded multiplier for table CSS.
fn normalized_table_zoom_scale(zoom_percent: f64) -> f64 {
    if !zoom_percent.is_finite() {
        return 1.0;
    }

    zoom_percent.clamp(5.0, 500.0) / 100.0
}

/// Builds a plain centered label for table-local empty states.
fn build_placeholder_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_halign(gtk::Align::Center);
    label.set_valign(gtk::Align::Center);
    label.set_hexpand(true);
    label.set_vexpand(true);
    label.add_css_class("dim-label");
    label
}

#[cfg(test)]
mod tests {
    use super::{COLUMN_WIDTH_LEADING_ROW_SAMPLE, sampled_row_indices};

    #[test]
    fn sampled_row_indices_always_include_the_leading_rows() {
        /*
         * The first chunk of rows is the most likely place users will spot
         * unusually long identifiers immediately after a query finishes, so we
         * always include that leading range in the width scan.
         */
        let indices = sampled_row_indices(COLUMN_WIDTH_LEADING_ROW_SAMPLE + 50);

        assert_eq!(
            indices[..COLUMN_WIDTH_LEADING_ROW_SAMPLE],
            (0..COLUMN_WIDTH_LEADING_ROW_SAMPLE).collect::<Vec<_>>(),
            "Column width sampling should always include the first 250 rows in order."
        );
    }

    #[test]
    fn sampled_row_indices_are_stable_and_include_remaining_rows() {
        /*
         * The post-leading sample must be deterministic so column widths do not
         * visibly jump between refreshes for the same result set.
         */
        let first_run = sampled_row_indices(1_000);
        let second_run = sampled_row_indices(1_000);

        assert_eq!(
            first_run, second_run,
            "Column width sampling should be deterministic for the same row count."
        );
        assert!(
            first_run.len() > COLUMN_WIDTH_LEADING_ROW_SAMPLE,
            "Column width sampling should include part of the remaining rows beyond the initial 250."
        );
    }
}
